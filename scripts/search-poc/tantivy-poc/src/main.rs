//! Tantivy 512 MB PoC：每本书一个独立索引目录（blueprints/65 §9）。
//!
//! 语义与 Groonga PoC 一致：规范化后的连续子串。归一化与切分在 export_corpus.py 完成，
//! 本程序只读取已规范化的文本。
//!   - 1 字查询：content_uni 字段上的 TermQuery。
//!   - ≥2 字查询：content_bi 字段（相邻二字，position = 字符下标）上的 PhraseQuery。
//!
//! 命令（每条输出一行 JSON）：
//!   build   --corpus F --index DIR
//!   query   --index DIR --books 0-499 --batch N --queries FILE [--out-dir DIR]
//!   single  --index DIR --book D --queries "a,b" --repeat N
//!   bench   --index DIR --books 0-499 --batch N --concurrency C --total T --queries "a,b"
//!
//! N2（全局单索引 + `document_id` 过滤）额外命令：
//!   build-unified  --corpus F --index DIR
//!   query-unified  --index DIR --queries FILE [--book D | --book-list 0,1] [--library L] [--collection C | --collection-list C1,C2] [--out-dir DIR]
//!   bench-unified  --index DIR --concurrency C --total T --queries "a,b" [--book D | --book-list ...] [--library L] [--collection ...]

use serde_json::{json, Value};
use std::error::Error;
use std::fs::{self, File};
use std::io::{BufRead, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::thread;
use std::time::Instant;

use tantivy::collector::DocSetCollector;
use tantivy::query::{BooleanQuery, Occur, PhraseQuery, Query, TermQuery, TermSetQuery};
use tantivy::schema::{
    Field, IndexRecordOption, Schema, TextFieldIndexing, TextOptions, FAST, INDEXED,
};
use tantivy::tokenizer::{Token, TokenStream, Tokenizer};
use tantivy::{doc, Index, IndexReader, ReloadPolicy, Searcher, TantivyDocument, Term};

type Res<T> = Result<T, Box<dyn Error + Send + Sync>>;

const BI_TOKENIZER: &str = "cngram2";
const UNI_TOKENIZER: &str = "cngram1";
const CONTENT_BI: &str = "content_bi";
const CONTENT_UNI: &str = "content_uni";
const CHUNK: &str = "chunk_id";
const DOC: &str = "document_id";
const LIBRARY: &str = "library_id";
const COLLECTION: &str = "collection_ids";
/// 写入预算。15 MB（tantivy 每线程下限）会在写入中途 flush，使一本 200 块的书被切成 2 段。
const WRITER_HEAP: usize = 64_000_000;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let result = match args.get(1).map(String::as_str) {
        Some("build") => {
            build(&path_arg(&args, "--corpus"), &path_arg(&args, "--index")).map(|v| vec![v])
        }
        Some("query") => query(
            &path_arg(&args, "--index"),
            &parse_books(&need(&args, "--books")),
            batch_arg(&args),
            &path_arg(&args, "--queries"),
            opt(&args, "--out-dir").map(PathBuf::from),
        ),
        Some("single") => single(
            &path_arg(&args, "--index"),
            need(&args, "--book").parse().expect("--book"),
            &split_queries(&need(&args, "--queries")),
            need(&args, "--repeat").parse().expect("--repeat"),
        ),
        Some("bench") => bench(
            &path_arg(&args, "--index"),
            &parse_books(&need(&args, "--books")),
            batch_arg(&args),
            need(&args, "--concurrency").parse().expect("--concurrency"),
            need(&args, "--total").parse().expect("--total"),
            &split_queries(&need(&args, "--queries")),
        ),
        Some("build-unified") => {
            build_unified(&path_arg(&args, "--corpus"), &path_arg(&args, "--index"))
                .map(|v| vec![v])
        }
        Some("query-unified") => query_unified(
            &path_arg(&args, "--index"),
            &path_arg(&args, "--queries"),
            scope_of(&args),
            opt(&args, "--out-dir").map(PathBuf::from),
        ),
        Some("bench-unified") => bench_unified(
            &path_arg(&args, "--index"),
            &split_queries(&need(&args, "--queries")),
            need(&args, "--concurrency").parse().expect("--concurrency"),
            need(&args, "--total").parse().expect("--total"),
            scope_of(&args),
        ),
        Some("replace-unified") => replace_unified(
            &path_arg(&args, "--index"),
            &path_arg(&args, "--corpus"),
            need(&args, "--book").parse().expect("--book"),
        )
        .map(|v| vec![v]),
        _ => Err("usage: tantivy-poc build|query|single|bench (see main.rs header)".into()),
    };
    match result {
        Ok(lines) => {
            for line in lines {
                println!("{line}");
            }
        }
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}

// ---------- 分词器与 schema ----------

/// 字符 n-gram 分词器。position 取字符下标，使相邻 n-gram 的位置连续，短语查询才能成立。
/// tantivy 自带的 NgramTokenizer 把所有 token 的 position 固定为 0，不能用于短语查询。
#[derive(Clone)]
struct CharNgram {
    n: usize,
    token: Token,
}

impl CharNgram {
    fn new(n: usize) -> Self {
        Self {
            n,
            token: Token::default(),
        }
    }
}

struct CharNgramStream<'a> {
    text: &'a str,
    /// 每个字符的字节起点，末尾追加 text.len()。
    bounds: Vec<usize>,
    n: usize,
    next: usize,
    token: &'a mut Token,
}

impl Tokenizer for CharNgram {
    type TokenStream<'a> = CharNgramStream<'a>;

    fn token_stream<'a>(&'a mut self, text: &'a str) -> CharNgramStream<'a> {
        self.token.reset();
        let mut bounds: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
        bounds.push(text.len());
        CharNgramStream {
            text,
            bounds,
            n: self.n,
            next: 0,
            token: &mut self.token,
        }
    }
}

impl TokenStream for CharNgramStream<'_> {
    fn advance(&mut self) -> bool {
        let chars = self.bounds.len() - 1;
        if self.next + self.n > chars {
            return false;
        }
        let from = self.bounds[self.next];
        let to = self.bounds[self.next + self.n];
        self.token.offset_from = from;
        self.token.offset_to = to;
        self.token.position = self.next;
        self.token.position_length = 1;
        self.token.text.clear();
        self.token.text.push_str(&self.text[from..to]);
        self.next += 1;
        true
    }

    fn token(&self) -> &Token {
        &*self.token
    }

    fn token_mut(&mut self) -> &mut Token {
        self.token
    }
}

struct Fields {
    chunk: Field,
    bi: Field,
    uni: Field,
}

fn schema() -> (Schema, Fields) {
    let mut sb = Schema::builder();
    let chunk = sb.add_u64_field(CHUNK, FAST);
    let bi = sb.add_text_field(
        CONTENT_BI,
        TextOptions::default().set_indexing_options(
            TextFieldIndexing::default()
                .set_tokenizer(BI_TOKENIZER)
                .set_index_option(IndexRecordOption::WithFreqsAndPositions),
        ),
    );
    let uni = sb.add_text_field(
        CONTENT_UNI,
        TextOptions::default().set_indexing_options(
            TextFieldIndexing::default()
                .set_tokenizer(UNI_TOKENIZER)
                .set_index_option(IndexRecordOption::Basic),
        ),
    );
    (sb.build(), Fields { chunk, bi, uni })
}

fn register_tokenizers(index: &Index) {
    index.tokenizers().register(BI_TOKENIZER, CharNgram::new(2));
    index
        .tokenizers()
        .register(UNI_TOKENIZER, CharNgram::new(1));
}

// ---------- 建索引 ----------

fn book_dir(root: &Path, did: u64) -> PathBuf {
    root.join(format!("book_{did}"))
}

fn build(corpus: &Path, root: &Path) -> Res<Value> {
    let t0 = Instant::now();
    fs::create_dir_all(root)?;
    let mut cur: Option<u64> = None;
    let mut rows: Vec<(u64, String)> = Vec::new();
    let (mut books, mut chunks) = (0u64, 0u64);
    // 假定语料按 did 连续排列（export_corpus.py 保证），以便流式处理，不把 100 MB 文本整体载入内存。
    for line in BufReader::new(File::open(corpus)?).lines() {
        let line = line?;
        let mut parts = line.splitn(3, '\t');
        let (cid, did, text) = match (parts.next(), parts.next(), parts.next()) {
            (Some(c), Some(d), Some(t)) => (c.parse::<u64>()?, d.parse::<u64>()?, t),
            _ => return Err(format!("bad corpus line: {:.40}", line).into()),
        };
        if cur != Some(did) {
            if let Some(prev) = cur {
                write_book(root, prev, &rows)?;
                books += 1;
                chunks += rows.len() as u64;
                rows.clear();
            }
            cur = Some(did);
        }
        rows.push((cid, unescape(text)));
    }
    if let Some(prev) = cur {
        write_book(root, prev, &rows)?;
        books += 1;
        chunks += rows.len() as u64;
    }
    Ok(json!({
        "cmd": "build",
        "books": books,
        "chunks": chunks,
        "seconds": round2(t0.elapsed().as_secs_f64()),
        "mem": mem_stats(),
    }))
}

/// 反转义 export_corpus.py 写入的 `\\` 与 `\n`。
fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
        } else if let Some(n) = it.next() {
            out.push(if n == 'n' { '\n' } else { n });
        }
    }
    out
}

fn write_book(root: &Path, did: u64, rows: &[(u64, String)]) -> Res<()> {
    let dir = book_dir(root, did);
    if dir.exists() {
        fs::remove_dir_all(&dir)?;
    }
    fs::create_dir_all(&dir)?;
    let (schema, f) = schema();
    let index = Index::create_in_dir(&dir, schema)?;
    register_tokenizers(&index);
    let mut writer = index.writer_with_num_threads::<TantivyDocument>(1, WRITER_HEAP)?;
    for (cid, text) in rows {
        writer
            .add_document(doc!(f.chunk => *cid, f.bi => text.as_str(), f.uni => text.as_str()))?;
    }
    writer.commit()?;
    writer.wait_merging_threads()?;
    Ok(())
}

// ---------- N2：全局单索引 + document_id 过滤 ----------

struct UnifiedFields {
    chunk: Field,
    doc: Field,
    library: Field,
    collection: Field,
    bi: Field,
    uni: Field,
}

/// PoC 的确定性映射：s2 每 100 本书一个书库；每本书两个集合（多值）。
fn library_of(did: u64) -> u64 {
    did / 100
}

fn collections_of(did: u64) -> [u64; 2] {
    [did % 7, 100 + (did % 3)]
}

fn schema_unified() -> (Schema, UnifiedFields) {
    let mut sb = Schema::builder();
    let chunk = sb.add_u64_field(CHUNK, FAST);
    // 既要能作为过滤条件（INDEXED），又要能从命中里取回（FAST）。
    let doc = sb.add_u64_field(DOC, FAST | INDEXED);
    let library = sb.add_u64_field(LIBRARY, INDEXED);
    let collection = sb.add_u64_field(COLLECTION, INDEXED);
    let bi = sb.add_text_field(
        CONTENT_BI,
        TextOptions::default().set_indexing_options(
            TextFieldIndexing::default()
                .set_tokenizer(BI_TOKENIZER)
                .set_index_option(IndexRecordOption::WithFreqsAndPositions),
        ),
    );
    let uni = sb.add_text_field(
        CONTENT_UNI,
        TextOptions::default().set_indexing_options(
            TextFieldIndexing::default()
                .set_tokenizer(UNI_TOKENIZER)
                .set_index_option(IndexRecordOption::Basic),
        ),
    );
    (
        sb.build(),
        UnifiedFields {
            chunk,
            doc,
            library,
            collection,
            bi,
            uni,
        },
    )
}

/// 把整份语料写入一个索引；`document_id` 作为普通字段，查询时再过滤。
fn build_unified(corpus: &Path, root: &Path) -> Res<Value> {
    let t0 = Instant::now();
    if root.exists() {
        fs::remove_dir_all(root)?;
    }
    fs::create_dir_all(root)?;
    let (schema, f) = schema_unified();
    let index = Index::create_in_dir(root, schema)?;
    register_tokenizers(&index);
    let mut writer = index.writer_with_num_threads::<TantivyDocument>(1, WRITER_HEAP)?;

    let (mut books, mut chunks) = (0u64, 0u64);
    let mut last: Option<u64> = None;
    for line in BufReader::new(File::open(corpus)?).lines() {
        let line = line?;
        let mut parts = line.splitn(3, '\t');
        let (cid, did, text) = match (parts.next(), parts.next(), parts.next()) {
            (Some(c), Some(d), Some(t)) => (c.parse::<u64>()?, d.parse::<u64>()?, t),
            _ => return Err(format!("bad corpus line: {:.40}", line).into()),
        };
        if last != Some(did) {
            books += 1;
            last = Some(did);
        }
        let text = unescape(text);
        let mut doc = TantivyDocument::new();
        doc.add_u64(f.chunk, cid);
        doc.add_u64(f.doc, did);
        doc.add_u64(f.library, library_of(did));
        for collection in collections_of(did) {
            doc.add_u64(f.collection, collection);
        }
        doc.add_text(f.bi, text.as_str());
        doc.add_text(f.uni, text.as_str());
        writer.add_document(doc)?;
        chunks += 1;
    }
    writer.commit()?;
    writer.wait_merging_threads()?;

    let size = dir_size(root)?;
    Ok(json!({
        "cmd": "build-unified",
        "books": books,
        "chunks": chunks,
        "seconds": round2(t0.elapsed().as_secs_f64()),
        "index_bytes": size,
        "mem": mem_stats(),
    }))
}

fn dir_size(root: &Path) -> Res<u64> {
    let mut total = 0u64;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let meta = entry.metadata()?;
            if meta.is_dir() {
                stack.push(entry.path());
            } else {
                total += meta.len();
            }
        }
    }
    Ok(total)
}

/// `--book` 或 `--book-list`；都不给则不过滤（全库）。
/// 单索引的四级 scope。
#[derive(Clone, Default)]
struct Scope {
    docs: Option<Vec<u64>>,
    library: Option<u64>,
    collections: Option<Vec<u64>>,
}

fn scope_of(args: &[String]) -> Scope {
    let docs = if let Some(b) = opt(args, "--book") {
        Some(vec![b.parse().expect("--book")])
    } else {
        opt(args, "--book-list").map(|s| parse_books(&s))
    };
    let library = opt(args, "--library").map(|s| s.parse().expect("--library"));
    let collections = if let Some(c) = opt(args, "--collection") {
        Some(vec![c.parse().expect("--collection")])
    } else {
        opt(args, "--collection-list").map(|s| parse_books(&s))
    };
    Scope {
        docs,
        library,
        collections,
    }
}

/// 单索引下的增量：先按 `document_id` 删除旧文档，再从语料重新写入这本书。
fn replace_unified(root: &Path, corpus: &Path, book: u64) -> Res<Value> {
    let t0 = Instant::now();
    let index = Index::open_in_dir(root)?;
    register_tokenizers(&index);
    let schema = index.schema();
    let chunk = schema.get_field(CHUNK)?;
    let doc = schema.get_field(DOC)?;
    let library = schema.get_field(LIBRARY)?;
    let collection = schema.get_field(COLLECTION)?;
    let bi = schema.get_field(CONTENT_BI)?;
    let uni = schema.get_field(CONTENT_UNI)?;
    let mut writer = index.writer_with_num_threads::<TantivyDocument>(1, WRITER_HEAP)?;
    writer.delete_term(Term::from_field_u64(doc, book));

    let mut replaced = 0u64;
    for line in BufReader::new(File::open(corpus)?).lines() {
        let line = line?;
        let mut parts = line.splitn(3, '\t');
        let (cid, did, text) = match (parts.next(), parts.next(), parts.next()) {
            (Some(c), Some(d), Some(t)) => (c.parse::<u64>()?, d.parse::<u64>()?, t),
            _ => return Err(format!("bad corpus line: {:.40}", line).into()),
        };
        if did != book {
            continue;
        }
        let text = unescape(text);
        let mut new_doc = TantivyDocument::new();
        new_doc.add_u64(chunk, cid);
        new_doc.add_u64(doc, did);
        new_doc.add_u64(library, library_of(did));
        for collection_id in collections_of(did) {
            new_doc.add_u64(collection, collection_id);
        }
        new_doc.add_text(bi, text.as_str());
        new_doc.add_text(uni, text.as_str());
        writer.add_document(new_doc)?;
        replaced += 1;
    }
    writer.commit()?;
    writer.wait_merging_threads()?;
    Ok(json!({
        "cmd": "replace-unified",
        "book": book,
        "replaced": replaced,
        "seconds": round2(t0.elapsed().as_secs_f64()),
        "mem": mem_stats(),
    }))
}

// ---------- 查询 ----------

/// 打开一本书的索引。Manual 重载策略不会为 reader 启动后台监听线程。
struct OpenBook {
    _index: Index,
    _reader: IndexReader,
    searcher: Searcher,
}

fn open_book(root: &Path, did: u64) -> Res<OpenBook> {
    let index = Index::open_in_dir(book_dir(root, did))?;
    let reader = index
        .reader_builder()
        .reload_policy(ReloadPolicy::Manual)
        .try_into()?;
    let searcher = reader.searcher();
    Ok(OpenBook {
        _index: index,
        _reader: reader,
        searcher,
    })
}

fn build_query(schema: &Schema, q: &str) -> Res<Box<dyn Query>> {
    content_query(schema, q)
}

/// 内容查询本身与索引形态无关：1 字查 uni，≥2 字用 bi 上的短语。
fn content_query(schema: &Schema, q: &str) -> Res<Box<dyn Query>> {
    let chars: Vec<char> = q.chars().collect();
    match chars.len() {
        0 => Err("empty query".into()),
        1 => {
            let uni = schema.get_field(CONTENT_UNI)?;
            Ok(Box::new(TermQuery::new(
                Term::from_field_text(uni, q),
                IndexRecordOption::Basic,
            )))
        }
        _ => {
            let bi = schema.get_field(CONTENT_BI)?;
            let terms: Vec<Term> = chars
                .windows(2)
                .map(|w| Term::from_field_text(bi, &w.iter().collect::<String>()))
                .collect();
            if terms.len() == 1 {
                let term = terms.into_iter().next().ok_or("unreachable")?;
                Ok(Box::new(TermQuery::new(
                    term,
                    IndexRecordOption::WithFreqsAndPositions,
                )))
            } else {
                Ok(Box::new(PhraseQuery::new(terms)))
            }
        }
    }
}

fn search_book(book: &OpenBook, q: &str, out: &mut Vec<u64>) -> Res<()> {
    let query = build_query(book.searcher.schema(), q)?;
    let docs = book.searcher.search(&*query, &DocSetCollector)?;
    let cols = (0..book.searcher.segment_readers().len())
        .map(|s| {
            book.searcher
                .segment_reader(s as u32)
                .fast_fields()
                .u64(CHUNK)
        })
        .collect::<tantivy::Result<Vec<_>>>()?;
    for addr in docs {
        let cid = cols[addr.segment_ord as usize]
            .first(addr.doc_id)
            .ok_or("document without chunk_id")?;
        out.push(cid);
    }
    Ok(())
}

struct RunStats {
    hits: Vec<(u64, u64)>,
    hit_count: usize,
    open_us: Vec<f64>,
    search_us: Vec<f64>,
    /// 每个批次的关闭（drop）耗时，一批可能包含多本书。
    close_us: Vec<f64>,
    batch_ms: Vec<f64>,
    /// 批次内全部书都打开、搜索完、尚未释放时的 RssAnon / RssFile（kB）。
    held_anon_kb: Vec<u64>,
    held_file_kb: Vec<u64>,
}

/// 按批打开 `batch` 本书（同时持有），逐本搜索，然后整批释放。
fn run_query(root: &Path, dids: &[u64], q: &str, batch: usize, keep: bool) -> Res<RunStats> {
    let mut st = RunStats {
        hits: Vec::new(),
        hit_count: 0,
        open_us: Vec::new(),
        search_us: Vec::new(),
        close_us: Vec::new(),
        batch_ms: Vec::new(),
        held_anon_kb: Vec::new(),
        held_file_kb: Vec::new(),
    };
    let mut ids = Vec::new();
    for group in dids.chunks(batch) {
        let bt = Instant::now();
        let mut opened = Vec::with_capacity(group.len());
        for &d in group {
            let t = Instant::now();
            opened.push(open_book(root, d)?);
            st.open_us.push(us(t));
        }
        for (&d, book) in group.iter().zip(&opened) {
            let t = Instant::now();
            ids.clear();
            search_book(book, q, &mut ids)?;
            st.search_us.push(us(t));
            st.hit_count += ids.len();
            if keep {
                st.hits.extend(ids.iter().map(|&c| (d, c)));
            }
        }
        let (anon, file) = rss_split();
        st.held_anon_kb.push(anon);
        st.held_file_kb.push(file);
        let t = Instant::now();
        drop(opened);
        st.close_us.push(us(t));
        st.batch_ms.push(ms(bt));
    }
    Ok(st)
}

fn query(
    root: &Path,
    dids: &[u64],
    batch: usize,
    queries_file: &Path,
    out_dir: Option<PathBuf>,
) -> Res<Vec<Value>> {
    let text = fs::read_to_string(queries_file)?;
    let queries: Vec<(String, String)> = text
        .lines()
        .filter(|l| !l.is_empty())
        .filter_map(|l| {
            l.split_once('\t')
                .map(|(k, q)| (k.to_string(), q.to_string()))
        })
        .collect();
    if let Some(d) = &out_dir {
        fs::create_dir_all(d)?;
    }
    let mut lines = Vec::new();
    for (i, (kind, q)) in queries.iter().enumerate() {
        let t0 = Instant::now();
        let mut st = run_query(root, dids, q, batch, out_dir.is_some())?;
        let wall = ms(t0);
        if let Some(d) = &out_dir {
            let mut w = BufWriter::new(File::create(d.join(format!("{i}.tsv")))?);
            for (did, cid) in &st.hits {
                writeln!(w, "{did}\t{cid}")?;
            }
            w.flush()?;
        }
        let mut v = summary(q, dids.len(), batch, &mut st);
        v["kind"] = json!(kind);
        v["qidx"] = json!(i);
        v["wall_ms"] = json!(round2(wall));
        lines.push(v);
    }
    lines.push(json!({"cmd": "query", "queries": queries.len(), "mem": mem_stats()}));
    Ok(lines)
}

fn single(root: &Path, did: u64, queries: &[String], repeat: usize) -> Res<Vec<Value>> {
    let mut lines = Vec::new();
    for q in queries {
        let mut first = 0.0;
        let (mut open, mut search, mut close, mut total) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let mut hits = 0;
        for r in 0..repeat {
            let mut st = run_query(root, &[did], q, 1, false)?;
            if r == 0 {
                first = st.batch_ms[0];
            }
            hits = st.hit_count;
            open.push(st.open_us.remove(0) / 1000.0);
            search.push(st.search_us.remove(0) / 1000.0);
            close.push(st.close_us.remove(0) / 1000.0);
            total.push(st.batch_ms.remove(0));
        }
        lines.push(json!({
            "cmd": "single",
            "book": did,
            "query": q,
            "repeat": repeat,
            "hits": hits,
            "first_total_ms": round2(first),
            "open_ms_p50": round2(pct(&mut open, 0.5)),
            "search_ms_p50": round2(pct(&mut search, 0.5)),
            "close_ms_p50": round2(pct(&mut close, 0.5)),
            "total_ms_p50": round2(pct(&mut total, 0.5)),
            "total_ms_p95": round2(pct(&mut total, 0.95)),
        }));
    }
    lines.push(json!({"cmd": "single", "mem": mem_stats()}));
    Ok(lines)
}

fn search_unified(searcher: &Searcher, q: &str, scope: &Scope) -> Res<Vec<(u64, u64)>> {
    let schema = searcher.schema();
    let mut clauses: Vec<(Occur, Box<dyn Query>)> = vec![(Occur::Must, content_query(schema, q)?)];
    if let Some(ids) = &scope.docs {
        if !ids.is_empty() {
            let field = schema.get_field(DOC)?;
            let terms = ids
                .iter()
                .map(|d| Term::from_field_u64(field, *d))
                .collect::<Vec<_>>();
            clauses.push((Occur::Must, Box::new(TermSetQuery::new(terms))));
        }
    }
    if let Some(library) = scope.library {
        let field = schema.get_field(LIBRARY)?;
        clauses.push((
            Occur::Must,
            Box::new(TermQuery::new(
                Term::from_field_u64(field, library),
                IndexRecordOption::Basic,
            )),
        ));
    }
    if let Some(collections) = &scope.collections {
        if !collections.is_empty() {
            let field = schema.get_field(COLLECTION)?;
            let terms = collections
                .iter()
                .map(|c| Term::from_field_u64(field, *c))
                .collect::<Vec<_>>();
            clauses.push((Occur::Must, Box::new(TermSetQuery::new(terms))));
        }
    }
    let query: Box<dyn Query> = if clauses.len() == 1 {
        clauses.pop().expect("content clause").1
    } else {
        Box::new(BooleanQuery::new(clauses))
    };
    let addrs = searcher.search(&*query, &DocSetCollector)?;
    let chunk_cols = (0..searcher.segment_readers().len())
        .map(|s| searcher.segment_reader(s as u32).fast_fields().u64(CHUNK))
        .collect::<tantivy::Result<Vec<_>>>()?;
    let doc_cols = (0..searcher.segment_readers().len())
        .map(|s| searcher.segment_reader(s as u32).fast_fields().u64(DOC))
        .collect::<tantivy::Result<Vec<_>>>()?;
    let mut out = Vec::with_capacity(addrs.len());
    for addr in addrs {
        let seg = addr.segment_ord as usize;
        let cid = chunk_cols[seg]
            .first(addr.doc_id)
            .ok_or("document without chunk_id")?;
        let did = doc_cols[seg]
            .first(addr.doc_id)
            .ok_or("document without document_id")?;
        out.push((did, cid));
    }
    Ok(out)
}

fn query_unified(
    root: &Path,
    queries_file: &Path,
    scope: Scope,
    out_dir: Option<PathBuf>,
) -> Res<Vec<Value>> {
    let text = fs::read_to_string(queries_file)?;
    let queries: Vec<(String, String)> = text
        .lines()
        .filter(|l| !l.is_empty())
        .filter_map(|l| {
            l.split_once('\t')
                .map(|(k, q)| (k.to_string(), q.to_string()))
        })
        .collect();
    let index = Index::open_in_dir(root)?;
    let reader = index
        .reader_builder()
        .reload_policy(ReloadPolicy::Manual)
        .try_into()?;
    let searcher = reader.searcher();
    if let Some(d) = &out_dir {
        fs::create_dir_all(d)?;
    }
    let mut lines = Vec::new();
    for (i, (kind, q)) in queries.iter().enumerate() {
        let t = Instant::now();
        let hits = search_unified(&searcher, q, &scope)?;
        let wall = ms(t);
        if let Some(d) = &out_dir {
            let mut w = BufWriter::new(File::create(d.join(format!("{i}.tsv")))?);
            for (did, cid) in &hits {
                writeln!(w, "{did}\t{cid}")?;
            }
            w.flush()?;
        }
        let books = hits
            .iter()
            .map(|(d, _)| *d)
            .collect::<std::collections::HashSet<_>>();
        lines.push(json!({
            "cmd": "query-unified",
            "qidx": i,
            "kind": kind,
            "query": q,
            "hits": hits.len(),
            "docs": books.len(),
            "filter_docs": scope.docs.as_ref().map(|d| d.len()),
            "filter_library": scope.library,
            "filter_collections": scope.collections.as_ref().map(|d| d.len()),
            "wall_ms": round2(wall),
        }));
    }
    lines.push(json!({"cmd": "query-unified", "queries": queries.len(), "mem": mem_stats()}));
    Ok(lines)
}

fn bench_unified(
    root: &Path,
    queries: &[String],
    concurrency: usize,
    total: usize,
    scope: Scope,
) -> Res<Vec<Value>> {
    let index = Index::open_in_dir(root)?;
    let reader = index
        .reader_builder()
        .reload_policy(ReloadPolicy::Manual)
        .try_into()?;
    let searcher = reader.searcher();
    let counter = AtomicUsize::new(0);
    let results: Mutex<Vec<(f64, usize)>> = Mutex::new(Vec::new());
    let t0 = Instant::now();
    thread::scope(|s| {
        for _ in 0..concurrency {
            let searcher = searcher.clone();
            let docs = &scope;
            let ctr = &counter;
            let res = &results;
            s.spawn(move || loop {
                let i = ctr.fetch_add(1, Ordering::Relaxed);
                if i >= total {
                    break;
                }
                let q = &queries[i % queries.len()];
                let t = Instant::now();
                let hits = search_unified(&searcher, q, docs).expect("bench-unified query failed");
                res.lock().expect("lock").push((ms(t), hits.len()));
            });
        }
    });
    let wall = ms(t0);
    let rs = results.into_inner().expect("lock");
    let mut req_ms: Vec<f64> = rs.iter().map(|r| r.0).collect();
    Ok(vec![json!({
        "cmd": "bench-unified",
        "concurrency": concurrency,
        "requests": total,
        "queries": queries,
        "filter_docs": scope.docs.as_ref().map(|d| d.len()),
        "filter_library": scope.library,
        "filter_collections": scope.collections.as_ref().map(|d| d.len()),
        "request_ms_p50": round2(pct(&mut req_ms, 0.5)),
        "request_ms_p95": round2(pct(&mut req_ms, 0.95)),
        "request_ms_max": round2(pct(&mut req_ms, 1.0)),
        "hits_sum": rs.iter().map(|r| r.1).sum::<usize>(),
        "wall_ms": round2(wall),
        "qps": round2(total as f64 / (wall / 1000.0)),
        "mem": mem_stats(),
    })])
}

/// 模拟多用户并发的全库搜索：每个请求遍历 `dids` 全部书，按 `batch` 分批。
fn bench(
    root: &Path,
    dids: &[u64],
    batch: usize,
    concurrency: usize,
    total: usize,
    queries: &[String],
) -> Res<Vec<Value>> {
    let counter = AtomicUsize::new(0);
    let results: Mutex<Vec<(f64, usize, f64)>> = Mutex::new(Vec::new());
    let t0 = Instant::now();
    thread::scope(|s| {
        for _ in 0..concurrency {
            s.spawn(|| loop {
                let i = counter.fetch_add(1, Ordering::Relaxed);
                if i >= total {
                    break;
                }
                let q = &queries[i % queries.len()];
                let t = Instant::now();
                let st = run_query(root, dids, q, batch, false).expect("bench query failed");
                let batch_max = st.batch_ms.iter().cloned().fold(0.0, f64::max);
                results
                    .lock()
                    .expect("lock")
                    .push((ms(t), st.hit_count, batch_max));
            });
        }
    });
    let wall = ms(t0);
    let rs = results.into_inner().expect("lock");
    let mut req_ms: Vec<f64> = rs.iter().map(|r| r.0).collect();
    let mut batch_max: Vec<f64> = rs.iter().map(|r| r.2).collect();
    Ok(vec![json!({
        "cmd": "bench",
        "books": dids.len(),
        "batch": batch,
        "concurrency": concurrency,
        "requests": total,
        "queries": queries,
        "request_ms_p50": round2(pct(&mut req_ms, 0.5)),
        "request_ms_p95": round2(pct(&mut req_ms, 0.95)),
        "request_ms_max": round2(pct(&mut req_ms, 1.0)),
        "batch_ms_max_p95": round2(pct(&mut batch_max, 0.95)),
        "hits_sum": rs.iter().map(|r| r.1).sum::<usize>(),
        "wall_ms": round2(wall),
        "qps": round2(total as f64 / (wall / 1000.0)),
        "mem": mem_stats(),
    })])
}

fn summary(q: &str, books: usize, batch: usize, st: &mut RunStats) -> Value {
    json!({
        "query": q,
        "books": books,
        "batch": batch,
        "hits": st.hit_count,
        "requests": st.batch_ms.len(),
        "batch_ms_p50": round2(pct(&mut st.batch_ms, 0.5)),
        "batch_ms_p95": round2(pct(&mut st.batch_ms, 0.95)),
        "batch_ms_max": round2(pct(&mut st.batch_ms, 1.0)),
        "open_us_p50": round1(pct(&mut st.open_us, 0.5)),
        "open_us_p95": round1(pct(&mut st.open_us, 0.95)),
        "search_us_p50": round1(pct(&mut st.search_us, 0.5)),
        "search_us_p95": round1(pct(&mut st.search_us, 0.95)),
        "close_us_p50": round1(pct(&mut st.close_us, 0.5)),
        "held_anon_mb_max": round1(st.held_anon_kb.iter().cloned().max().unwrap_or(0) as f64 / 1024.0),
        "held_file_mb_max": round1(st.held_file_kb.iter().cloned().max().unwrap_or(0) as f64 / 1024.0),
    })
}

// ---------- 内存与工具函数 ----------

/// 读取容器 cgroup（memory.peak 含页缓存）与进程自身的 RSS/HWM。
fn mem_stats() -> Value {
    let cg = |f: &str| fs::read_to_string(format!("/sys/fs/cgroup/{f}")).unwrap_or_default();
    let stat = cg("memory.stat");
    let events = cg("memory.events");
    let status = fs::read_to_string("/proc/self/status").unwrap_or_default();
    json!({
        "cg_current": cg("memory.current").trim().parse::<u64>().ok(),
        "cg_peak": cg("memory.peak").trim().parse::<u64>().ok(),
        "cg_anon": stat_field(&stat, "anon"),
        "cg_file": stat_field(&stat, "file"),
        "cg_oom_kill": stat_field(&events, "oom_kill"),
        "proc_rss_kb": status_kb(&status, "VmRSS"),
        "proc_hwm_kb": status_kb(&status, "VmHWM"),
        "proc_rss_anon_kb": status_kb(&status, "RssAnon"),
        "proc_rss_file_kb": status_kb(&status, "RssFile"),
    })
}

fn rss_split() -> (u64, u64) {
    let status = fs::read_to_string("/proc/self/status").unwrap_or_default();
    (
        status_kb(&status, "RssAnon").unwrap_or(0),
        status_kb(&status, "RssFile").unwrap_or(0),
    )
}

fn stat_field(text: &str, key: &str) -> Option<u64> {
    text.lines().find_map(|l| {
        let mut it = l.split_whitespace();
        if it.next()? == key {
            it.next()?.parse().ok()
        } else {
            None
        }
    })
}

fn status_kb(text: &str, key: &str) -> Option<u64> {
    text.lines().find_map(|l| {
        let rest = l.strip_prefix(key)?.strip_prefix(':')?;
        rest.split_whitespace().next()?.parse().ok()
    })
}

fn opt(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1).cloned())
}

fn need(args: &[String], name: &str) -> String {
    opt(args, name).unwrap_or_else(|| panic!("missing {name}"))
}

fn path_arg(args: &[String], name: &str) -> PathBuf {
    PathBuf::from(need(args, name))
}

fn batch_arg(args: &[String]) -> usize {
    opt(args, "--batch")
        .map(|s| s.parse().expect("--batch"))
        .unwrap_or(50)
}

fn parse_books(spec: &str) -> Vec<u64> {
    if let Some((lo, hi)) = spec.split_once('-') {
        let (lo, hi): (u64, u64) = (lo.parse().expect("books"), hi.parse().expect("books"));
        (lo..=hi).collect()
    } else {
        spec.split(',').map(|x| x.parse().expect("books")).collect()
    }
}

fn split_queries(s: &str) -> Vec<String> {
    s.split(',')
        .filter(|x| !x.is_empty())
        .map(String::from)
        .collect()
}

fn pct(v: &mut [f64], p: f64) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let idx = ((v.len() as f64 * p) as usize).min(v.len() - 1);
    v[idx]
}

fn us(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e6
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

fn round1(x: f64) -> f64 {
    (x * 10.0).round() / 10.0
}

fn round2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}
