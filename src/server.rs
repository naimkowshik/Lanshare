use std::{
    collections::{HashMap, HashSet},
    net::{IpAddr, SocketAddr},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, RwLock},
    time::{Instant, UNIX_EPOCH},
};

use axum::{
    body::Body,
    extract::{ConnectInfo, DefaultBodyLimit, Multipart, Path as UrlPath, Query, Request, State},
    http::{header, HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{delete, get, post},
    Form, Json, Router,
};
use serde::{Deserialize, Serialize};
use tokio::{fs, io::AsyncWriteExt};
use tokio_util::io::ReaderStream;

pub struct Device {
    pub ua: String,
    pub last: Instant,
}
#[derive(Serialize, Clone)]
pub struct Clip {
    pub id: u64,
    pub text: String,
    pub from: String,
}
pub struct AppState {
    pub dir: RwLock<PathBuf>,
    pub log: Mutex<Vec<String>>,
    pub error: Mutex<Option<String>>,
    pub devices: Mutex<HashMap<IpAddr, Device>>,
    pub blocked: Mutex<HashSet<IpAddr>>,
    pub clips: Mutex<Vec<Clip>>,
    pub accent: RwLock<String>,
}
impl AppState {
    pub fn new(dir: PathBuf) -> Arc<Self> {
        Arc::new(Self {
            dir: RwLock::new(dir),
            log: Mutex::new(vec![]),
            error: Mutex::new(None),
            devices: Mutex::new(HashMap::new()),
            blocked: Mutex::new(HashSet::new()),
            clips: Mutex::new(vec![]),
            accent: RwLock::new("#6366f1".to_string()),
        })
    }
    pub fn add_clip(&self, text: String, from: &str) {
        let text: String = text.trim().chars().take(20000).collect();
        if text.is_empty() {
            return;
        }
        let mut c = self.clips.lock().unwrap();
        let id = c.last().map(|x| x.id + 1).unwrap_or(1);
        c.push(Clip { id, text, from: from.to_string() });
        if c.len() > 30 {
            c.remove(0);
        }
        drop(c);
        self.log(format!("Text from {from}"));
    }
    pub fn remove_clip(&self, id: u64) {
        self.clips.lock().unwrap().retain(|c| c.id != id);
    }
    pub fn dir(&self) -> PathBuf {
        self.dir.read().unwrap().clone()
    }
    pub fn log(&self, msg: String) {
        let mut l = self.log.lock().unwrap();
        l.push(msg);
        if l.len() > 100 {
            l.remove(0);
        }
    }
}
type Shared = Arc<AppState>;
type ApiError = (StatusCode, String);

#[derive(Serialize)]
struct FileInfo {
    name: String,
    size: u64,
    modified: u64,
}
#[derive(Deserialize)]
struct DlQuery {
    inline: Option<u8>,
}

fn internal<E: std::fmt::Display>(e: E) -> ApiError {
    (StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
}

fn safe_name(raw: &str) -> Option<String> {
    let name = Path::new(raw.replace('\\', "/").as_str())
        .file_name()?
        .to_string_lossy()
        .to_string();
    if name.is_empty() || name == "." || name == ".." { None } else { Some(name) }
}

async fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let mut path = dir.join(name);
    let p = Path::new(name);
    let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    let mut i = 1;
    while fs::try_exists(&path).await.unwrap_or(false) {
        path = dir.join(format!("{stem} ({i}){ext}"));
        i += 1;
    }
    path
}

fn percent_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{:02X}", b),
        })
        .collect()
}

/// Only safe-to-preview types. Everything else is a forced download.
fn preview_mime(name: &str) -> Option<&'static str> {
    let ext = Path::new(name).extension()?.to_str()?.to_lowercase();
    Some(match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "pdf" => "application/pdf",
        _ => return None,
    })
}

// ---------- handlers ----------

async fn index() -> Html<&'static str> {
    Html(include_str!("../static/index.html"))
}

async fn list_files(State(s): State<Shared>) -> Result<Json<Vec<FileInfo>>, ApiError> {
    let mut out = Vec::new();
    let mut rd = fs::read_dir(&s.dir()).await.map_err(internal)?;
    while let Some(entry) = rd.next_entry().await.map_err(internal)? {
        let meta = entry.metadata().await.map_err(internal)?;
        if meta.is_file() {
            let modified = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or(0);
            out.push(FileInfo {
                name: entry.file_name().to_string_lossy().to_string(),
                size: meta.len(),
                modified,
            });
        }
    }
    out.sort_by(|a, b| b.modified.cmp(&a.modified));
    Ok(Json(out))
}

async fn download(
    State(s): State<Shared>,
    UrlPath(name): UrlPath<String>,
    Query(q): Query<DlQuery>,
) -> Result<Response, ApiError> {
    let name = safe_name(&name).ok_or((StatusCode::BAD_REQUEST, "bad name".into()))?;
    let file = fs::File::open(s.dir().join(&name))
        .await
        .map_err(|_| (StatusCode::NOT_FOUND, "file not found".to_string()))?;
    let len = file.metadata().await.map_err(internal)?.len();

    let (ctype, disp) = match (q.inline, preview_mime(&name)) {
        (Some(1), Some(m)) => (m, "inline".to_string()),
        _ => ("application/octet-stream", "attachment".to_string()),
    };
    let disposition = format!("{disp}; filename*=UTF-8''{}", percent_encode(&name));
    let mut res = Response::new(Body::from_stream(ReaderStream::new(file)));
    let h = res.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(ctype));
    h.insert(header::CONTENT_LENGTH, HeaderValue::from(len));
    h.insert(header::CONTENT_DISPOSITION, HeaderValue::from_str(&disposition).map_err(internal)?);
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    Ok(res)
}

async fn upload(State(s): State<Shared>, mut multipart: Multipart) -> Result<impl IntoResponse, ApiError> {
    let mut saved = 0;
    while let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?
    {
        let Some(raw) = field.file_name().map(|x| x.to_string()) else { continue };
        let Some(name) = safe_name(&raw) else { continue };
        let path = unique_path(&s.dir(), &name).await;
        let mut file = fs::File::create(&path).await.map_err(internal)?;
        while let Some(chunk) = field
            .chunk()
            .await
            .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?
        {
            file.write_all(&chunk).await.map_err(internal)?;
        }
        file.flush().await.map_err(internal)?;
        s.log(format!("Received  {name}"));
        saved += 1;
    }
    Ok(format!("saved {saved}"))
}

async fn remove(State(s): State<Shared>, UrlPath(name): UrlPath<String>) -> Result<StatusCode, ApiError> {
    let name = safe_name(&name).ok_or((StatusCode::BAD_REQUEST, "bad name".into()))?;
    fs::remove_file(s.dir().join(&name))
        .await
        .map_err(|_| (StatusCode::NOT_FOUND, "file not found".to_string()))?;
    s.log(format!("Deleted  {name}"));
    Ok(StatusCode::NO_CONTENT)
}

// ---------- devices, text sharing, zip ----------

fn short_ua(ua: &str) -> String {
    let os = if ua.contains("Android") { "Android" } else if ua.contains("iPhone") || ua.contains("iPad") { "iOS" } else if ua.contains("Windows") { "Windows" } else if ua.contains("Mac OS") { "macOS" } else if ua.contains("Linux") { "Linux" } else { "device" };
    let br = if ua.contains("Edg/") { "Edge" } else if ua.contains("Firefox/") { "Firefox" } else if ua.contains("Chrome/") { "Chrome" } else if ua.contains("Safari/") { "Safari" } else { "Browser" };
    format!("{br} on {os}")
}

/// Records every device that polls the API and refuses blocked ones.
async fn track(State(s): State<Shared>, ConnectInfo(addr): ConnectInfo<SocketAddr>, req: Request, next: Next) -> Response {
    let ip = addr.ip();
    if s.blocked.lock().unwrap().contains(&ip) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if req.uri().path().starts_with("/api/") {
        let ua = req.headers().get(header::USER_AGENT).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
        let mut d = s.devices.lock().unwrap();
        let e = d.entry(ip).or_insert_with(|| Device { ua: short_ua(&ua), last: Instant::now() });
        e.last = Instant::now();
    }
    next.run(req).await
}

#[derive(Deserialize)]
struct ClipIn {
    text: String,
}
async fn clips_list(State(s): State<Shared>) -> Json<Vec<Clip>> {
    let mut v = s.clips.lock().unwrap().clone();
    v.reverse();
    Json(v)
}
async fn clips_add(State(s): State<Shared>, Json(b): Json<ClipIn>) -> StatusCode {
    s.add_clip(b.text, "Phone");
    StatusCode::NO_CONTENT
}
async fn clips_del(State(s): State<Shared>, UrlPath(id): UrlPath<u64>) -> StatusCode {
    s.remove_clip(id);
    StatusCode::NO_CONTENT
}

#[derive(Serialize)]
struct Info {
    accent: String,
}
async fn info(State(s): State<Shared>) -> Json<Info> {
    Json(Info { accent: s.accent.read().unwrap().clone() })
}

#[derive(Deserialize)]
struct ZipForm {
    names: String,
}
/// Several files -> one ZIP (stored, no compression, so it is fast). Names are separated by "|".
async fn zip_download(State(s): State<Shared>, Form(f): Form<ZipForm>) -> Result<Response, ApiError> {
    let dir = s.dir();
    let names: Vec<String> = f.names.split('|').filter_map(safe_name).collect();
    if names.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "no files".into()));
    }
    let nanos = std::time::SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let tmp = std::env::temp_dir().join(format!("lanshare-{nanos}.zip"));
    let tmp2 = tmp.clone();
    tokio::task::spawn_blocking(move || -> std::io::Result<()> {
        let mut z = zip::ZipWriter::new(std::fs::File::create(&tmp2)?);
        let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored).large_file(true);
        for n in names {
            let p = dir.join(&n);
            if p.is_file() {
                z.start_file(n, opt)?;
                std::io::copy(&mut std::fs::File::open(&p)?, &mut z)?;
            }
        }
        z.finish()?;
        Ok(())
    })
    .await
    .map_err(internal)?
    .map_err(internal)?;
    let file = fs::File::open(&tmp).await.map_err(internal)?;
    let len = file.metadata().await.map_err(internal)?.len();
    let _ = fs::remove_file(&tmp).await; // Windows keeps it alive until the stream closes
    s.log("Sent ZIP to phone".to_string());
    let mut res = Response::new(Body::from_stream(ReaderStream::new(file)));
    let h = res.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("application/zip"));
    h.insert(header::CONTENT_LENGTH, HeaderValue::from(len));
    h.insert(header::CONTENT_DISPOSITION, HeaderValue::from_static("attachment; filename=\"lanshare-files.zip\""));
    Ok(res)
}

// ---------- run ----------

pub async fn run(state: Arc<AppState>, port: u16) -> std::io::Result<()> {
    fs::create_dir_all(state.dir()).await?;
    let app = Router::new()
        .route("/", get(index))
        .route("/api/files", get(list_files))
        .route("/download/:name", get(download))
        .route("/files/:name", delete(remove))
        .route("/upload", post(upload))
        .route("/zip", post(zip_download))
        .route("/api/info", get(info))
        .route("/api/clips", get(clips_list).post(clips_add))
        .route("/api/clips/:id", delete(clips_del))
        .layer(DefaultBodyLimit::disable())
        .layer(middleware::from_fn_with_state(state.clone(), track))
        .with_state(state);
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>()).await
}
