//! Web development gateway for Tarvos.
//! Provides Flask/FastAPI/Django detection, process management, and HTTP proxying.

use axum::{
    extract::{Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    io::{Read, Write},
    path::PathBuf,
    process::Command as StdCommand,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::fs;

/// Available Python web frameworks
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum WebFramework {
    Flask,
    FastAPI,
    Django,
    Unknown,
}

/// Detected framework info
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FrameworkInfo {
    pub framework: WebFramework,
    pub confidence: f32,
    pub app_file: Option<String>,
    pub app_variable: Option<String>,
    /// True when the application requires the framework to be installed.
    pub needs_requirements: bool,
    /// True when the framework is imported/referenced in application source code.
    pub used_in_source: bool,
    /// True when the framework is declared as a dependency in project metadata
    /// (requirements.txt, pyproject.toml, setup.py, setup.cfg, Pipfile).
    pub declared_dependency: bool,
    /// Human-readable reasons for the detection outcome.
    pub reasons: Vec<String>,
}

/// A single project file discovered on disk, together with its contents.
#[derive(Debug, Clone)]
pub struct ProjectFile {
    pub path: PathBuf,
    pub content: String,
}

/// Result of detecting which web framework a Python project actually uses.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FrameworkDetection {
    /// Framework that was detected, or `Unknown` when none could be determined.
    pub framework: WebFramework,
    /// Confidence in the detection (0.0 = none, 1.0 = certain).
    pub confidence: f32,
    /// File that defines the application object, if any.
    pub app_file: Option<String>,
    /// Name of the variable holding the application object, if any.
    pub app_variable: Option<String>,
    /// True when the framework is imported/used in the application source code.
    pub used_in_source: bool,
    /// True when the framework is declared as a dependency in project metadata.
    pub declared_dependency: bool,
    /// Human-readable reasons for the detection outcome.
    pub reasons: Vec<String>,
}

impl From<&FrameworkDetection> for FrameworkInfo {
    fn from(d: &FrameworkDetection) -> Self {
        FrameworkInfo {
            framework: d.framework.clone(),
            confidence: d.confidence,
            app_file: d.app_file.clone(),
            app_variable: d.app_variable.clone(),
            needs_requirements: d.used_in_source || d.declared_dependency,
            used_in_source: d.used_in_source,
            declared_dependency: d.declared_dependency,
            reasons: d.reasons.clone(),
        }
    }
}

/// Collected signals for one framework while scanning Python source code.
#[derive(Default, Clone)]
struct FrameworkSignal {
    imported: bool,
    app_variable: Option<String>,
}

/// Running web app state
#[derive(Debug, Clone)]
pub struct RunningWebApp {
    pub process_id: Option<u32>,
    pub framework: WebFramework,
    pub app_file: PathBuf,
    pub port: u16,
    pub working_dir: PathBuf,
    pub started_at: u64,
}

/// Shared state for tracking running web apps
#[derive(Clone, Default)]
pub struct WebAppState {
    pub apps: Arc<Mutex<HashMap<String, RunningWebApp>>>,
    /// Process IDs of running child processes, used for graceful shutdown.
    pub children: Arc<Mutex<HashMap<String, u32>>>,
}

/// Request to detect framework from Python code
#[derive(Deserialize)]
pub struct DetectRequest {
    pub code: String,
    pub filename: Option<String>,
}

/// Request to start a web app
#[derive(Deserialize)]
pub struct StartWebAppRequest {
    pub app_file: String,
    pub framework: Option<WebFramework>,
    pub app_variable: Option<String>,
    pub host: Option<String>,
    pub port: Option<u16>,
    pub working_dir: Option<String>,
}

/// Response for web app operations
#[derive(Serialize)]
pub struct WebAppResponse {
    pub success: bool,
    pub message: String,
    pub framework: Option<String>,
    pub port: Option<u16>,
    pub url: Option<String>,
}

// Web.rs - Part 2: Routes and detect_framework
/// Create web routes with shared state
pub fn web_routes(state: WebAppState) -> Router {
    Router::new()
        .route("/api/v1/tarvos/web/upload", post(upload_web_app))
        .route("/api/v1/tarvos/web/detect", post(detect_framework))
        .route("/api/v1/tarvos/web/start", post(start_web_app))
        .route("/api/v1/tarvos/web/status", get(web_app_status))
        .route("/api/v1/tarvos/web/stop", post(stop_web_app))
        .with_state(state)
}

/// Detect web framework from Python code
async fn detect_framework(
    Json(request): Json<DetectRequest>,
) -> Result<Json<FrameworkInfo>, (StatusCode, String)> {
    let code = &request.code;
    let filename = request.filename.as_deref().unwrap_or("app.py");
    let mut detection = detect_framework_from_source(code);
    detection.app_file = Some(filename.to_string());
    Ok(Json(FrameworkInfo::from(&detection)))
}

/// Scan Python source for web-framework imports and application structures.
///
/// The decision is based on source content (imports and application
/// instantiation), never on the file name alone. A file name is only reported,
/// never used to infer the framework.
pub fn detect_framework_from_source(code: &str) -> FrameworkDetection {
    let mut flask = FrameworkSignal::default();
    let mut fastapi = FrameworkSignal::default();
    let mut django = FrameworkSignal::default();

    for raw_line in code.lines() {
        let line = strip_python_comment(raw_line).trim();

        if is_python_import(line, "flask") {
            flask.imported = true;
        }
        if let Some(var) = app_variable_assignment(line, "Flask(") {
            flask.imported = true;
            flask.app_variable = flask.app_variable.or(Some(var));
        }

        if is_python_import(line, "fastapi") {
            fastapi.imported = true;
        }
        if let Some(var) = app_variable_assignment(line, "FastAPI(") {
            fastapi.imported = true;
            fastapi.app_variable = fastapi.app_variable.or(Some(var));
        }

        if is_python_import(line, "django") {
            django.imported = true;
        }
        if line.contains("get_wsgi_application()")
            || line.contains("get_asgi_application()")
            || line.contains("django.core.wsgi")
            || line.contains("django.core.asgi")
        {
            django.imported = true;
            if django.app_variable.is_none() {
                django.app_variable = app_variable_assignment(line, "get_wsgi_application()")
                    .or_else(|| app_variable_assignment(line, "get_asgi_application()"))
                    .or(Some("application".to_string()));
            }
        }
    }

    let mut candidates: Vec<(WebFramework, FrameworkSignal)> = vec![
        (WebFramework::Flask, flask),
        (WebFramework::FastAPI, fastapi),
        (WebFramework::Django, django),
    ];
    candidates.sort_by(|a, b| {
        let rank = |s: &FrameworkSignal| (s.imported as u8, s.app_variable.is_some() as u8);
        rank(&b.1).cmp(&rank(&a.1))
    });

    let (best_framework, best_signal) = candidates.into_iter().next().unwrap();
    let mut reasons = Vec::new();
    let (framework, confidence, used_in_source) = if best_signal.imported {
        let confidence = if best_signal.app_variable.is_some() {
            0.95
        } else {
            0.72
        };
        reasons.push(format!(
            "{} imported in source{}",
            framework_str(&best_framework),
            best_signal
                .app_variable
                .as_deref()
                .map(|v| format!(", application object `{}`", v))
                .unwrap_or_default()
        ));
        (best_framework, confidence, true)
    } else {
        reasons.push(format!(
            "no {} import found in source code",
            framework_str(&best_framework)
        ));
        (WebFramework::Unknown, 0.0, false)
    };

    FrameworkDetection {
        framework,
        confidence,
        app_file: None,
        app_variable: best_signal.app_variable.clone(),
        used_in_source,
        declared_dependency: false,
        reasons,
    }
}

/// Detect the web framework for a project described by its in-memory files.
///
/// Source usage takes priority over declared metadata dependencies: a framework
/// listed in requirements.txt but never imported is reported as a declared
/// dependency only, not as the framework actually used by the application.
pub fn detect_project_framework(files: &[ProjectFile]) -> FrameworkDetection {
    let python_files: Vec<&ProjectFile> = files
        .iter()
        .filter(|f| f.path.extension().and_then(|e| e.to_str()) == Some("py"))
        .collect();
    let metadata_files: Vec<&ProjectFile> = files
        .iter()
        .filter(|f| f.path.extension().and_then(|e| e.to_str()) != Some("py"))
        .collect();

    let mut best: Option<FrameworkDetection> = None;
    for file in python_files {
        let mut detection = detect_framework_from_source(&file.content);
        detection.app_file = Some(
            file.path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("app.py")
                .to_string(),
        );
        let better = best
            .as_ref()
            .map_or(true, |b| detection.confidence > b.confidence);
        if better {
            best = Some(detection);
        }
    }

    let mut detection = best.unwrap_or_else(|| FrameworkDetection {
        framework: WebFramework::Unknown,
        confidence: 0.0,
        app_file: None,
        app_variable: None,
        used_in_source: false,
        declared_dependency: false,
        reasons: vec!["No Python source files found".to_string()],
    });

    let declared = declared_project_dependencies(&metadata_files);
    for framework in [
        WebFramework::Flask,
        WebFramework::FastAPI,
        WebFramework::Django,
    ] {
        let name = framework_str(&framework).to_lowercase();
        if declared.contains(&name) {
            detection.declared_dependency = true;
            detection.reasons.push(format!(
                "{} declared in project metadata",
                framework_str(&framework)
            ));
            if detection.framework == WebFramework::Unknown && !detection.used_in_source {
                detection.reasons.push(format!(
                    "{} is declared but not imported in source",
                    framework_str(&framework)
                ));
            }
        }
    }
    detection
}

/// Detect the web framework for a project on disk by reading its files.
pub fn detect_project_framework_on_disk(
    project_dir: &std::path::Path,
) -> anyhow::Result<FrameworkDetection> {
    let mut files = Vec::new();
    collect_project_files(project_dir, project_dir, &mut files, 0)?;
    Ok(detect_project_framework(&files))
}

/// Recursively collect Python sources and project-metadata files (depth bounded).
fn collect_project_files(
    root: &std::path::Path,
    dir: &std::path::Path,
    files: &mut Vec<ProjectFile>,
    depth: usize,
) -> anyhow::Result<()> {
    if depth > 6 {
        return Ok(());
    }
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return Ok(()),
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if matches!(
                name.as_ref(),
                "node_modules" | ".git" | "target" | "__pycache__" | ".venv" | "venv"
            ) {
                continue;
            }
            collect_project_files(root, &path, files, depth + 1)?;
        } else if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            let is_python = ext == "py";
            let is_metadata = matches!(ext, "txt" | "toml" | "cfg" | "in")
                || path.file_name().unwrap_or_default() == "Pipfile"
                || path.file_name().unwrap_or_default() == "setup.py";
            if is_python || is_metadata {
                if let Ok(content) = std::fs::read_to_string(&path) {
                    files.push(ProjectFile {
                        path: path.strip_prefix(root).unwrap_or(&path).to_path_buf(),
                        content,
                    });
                }
            }
        }
    }
    Ok(())
}

/// Strip a trailing Python comment (naive: splits on the first `#`).
fn strip_python_comment(line: &str) -> &str {
    line.split('#').next().unwrap_or(line)
}

/// True when `line` is an import of `module` (optionally a submodule).
fn is_python_import(line: &str, module: &str) -> bool {
    let rest = line
        .strip_prefix("import ")
        .or_else(|| line.strip_prefix("from "));
    let Some(rest) = rest else {
        return false;
    };
    let first = rest.split_whitespace().next().unwrap_or("");
    let name = first.trim_end_matches(',').trim_end_matches(';');
    name == module
        || name.starts_with(&format!("{}.", module))
        || name.starts_with(&format!("{} as", module))
}

/// Extract the variable assigned to a constructor call, e.g. `app = Flask(__name__)`.
fn app_variable_assignment(line: &str, call_pattern: &str) -> Option<String> {
    let idx = line.find(call_pattern)?;
    let before = line[..idx].trim_end();
    let eq = before.rfind('=')?;
    let var = before[..eq].trim();
    if var.is_empty()
        || var.contains(char::is_whitespace)
        || var.contains('(')
        || var.contains(')')
        || var.contains(',')
        || var.contains('[')
        || var.contains(']')
    {
        return None;
    }
    Some(var.to_string())
}

/// Framework dependency names declared in project-metadata file contents.
fn declared_project_dependencies(files: &[&ProjectFile]) -> Vec<String> {
    let mut found = Vec::new();
    for file in files {
        for name in declared_names_in_content(&file.content) {
            if !found.contains(&name) {
                found.push(name);
            }
        }
    }
    found
}

/// Extract lowercase requirement names from the contents of one metadata file.
fn declared_names_in_content(content: &str) -> Vec<String> {
    let mut names = Vec::new();
    for raw_line in content.lines() {
        let line = strip_python_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }
        // Pipfile: `flask = "*"`
        if let Some((name, _)) = line.split_once('=') {
            let name = requirement_name(name.trim());
            if is_framework_name(&name) {
                names.push(name);
                continue;
            }
        }
        // requirements.txt / pyproject / setup.py requirement specifiers.
        let name = requirement_name(line);
        if is_framework_name(&name) {
            names.push(name);
        }
    }
    names
}

fn requirement_name(spec: &str) -> String {
    let spec = spec.trim().trim_matches(|c| c == '"' || c == '\'');
    let spec = spec
        .split(|c: char| {
            c == '='
                || c == '>'
                || c == '<'
                || c == '!'
                || c == ';'
                || c == '['
                || c == ','
                || c.is_whitespace()
        })
        .next()
        .unwrap_or("");
    spec.trim().to_lowercase()
}

fn is_framework_name(name: &str) -> bool {
    matches!(name, "flask" | "fastapi" | "django")
}

/// Merge declared metadata dependencies into a source-based detection.
pub fn merge_declared_dependencies(
    mut detection: FrameworkDetection,
    files: &[ProjectFile],
) -> FrameworkDetection {
    let metadata: Vec<&ProjectFile> = files
        .iter()
        .filter(|f| f.path.extension().and_then(|e| e.to_str()) != Some("py"))
        .collect();
    let declared = declared_project_dependencies(&metadata);
    for name in declared {
        let framework = match name.as_str() {
            "flask" => WebFramework::Flask,
            "fastapi" => WebFramework::FastAPI,
            "django" => WebFramework::Django,
            _ => continue,
        };
        detection.declared_dependency = true;
        detection.reasons.push(format!(
            "{} declared in project metadata",
            framework_str(&framework)
        ));
        if detection.framework == WebFramework::Unknown && !detection.used_in_source {
            detection.reasons.push(format!(
                "{} is declared but not imported in source",
                framework_str(&framework)
            ));
        }
    }
    detection
}

/// Upload a Python web application file
async fn upload_web_app(
    State(_state): State<WebAppState>,
    headers: HeaderMap,
    mut multipart: axum::extract::Multipart,
) -> Result<Response, (StatusCode, String)> {
    let mut payload: Option<(String, Vec<u8>)> = None;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, format!("multipart error: {}", e)))?
    {
        let fname = field.file_name().unwrap_or("upload.py").to_owned();
        let bytes = field
            .bytes()
            .await
            .map_err(|e| (StatusCode::BAD_REQUEST, format!("read error: {}", e)))?;

        if bytes.len() > 50 * 1024 * 1024 {
            return Err((
                StatusCode::PAYLOAD_TOO_LARGE,
                "upload exceeds 50 MiB limit".to_string(),
            ));
        }

        if payload.is_some() {
            return Err((
                StatusCode::BAD_REQUEST,
                "send exactly one Python file".to_string(),
            ));
        }

        payload = Some((fname, bytes.to_vec()));
    }

    let (fname, bytes) = payload.ok_or_else(|| {
        (
            StatusCode::BAD_REQUEST,
            "multipart payload is required".to_string(),
        )
    })?;

    // Determine workspace path
    let session_id = headers
        .get("x-tarvos-session-id")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("default");

    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let workspace = home
        .join(".tarvos")
        .join("workspaces")
        .join("v1.3.1")
        .join("sessions")
        .join(session_id)
        .join("workspace");

    fs::create_dir_all(&workspace).await.map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("create dir: {}", e),
        )
    })?;

    let file_path = workspace.join(&fname);
    fs::write(&file_path, &bytes).await.map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("write file: {}", e),
        )
    })?;

    // Detect framework
    let code = String::from_utf8_lossy(&bytes).to_string();
    let detect_req = DetectRequest {
        code,
        filename: Some(fname.clone()),
    };
    let framework_info = detect_framework(Json(detect_req)).await?;

    Ok((
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/json")],
        Json(WebAppResponse {
            success: true,
            message: format!("Uploaded {} successfully", fname),
            framework: Some(format!("{:?}", framework_info.framework)),
            port: None,
            url: None,
        }),
    )
        .into_response())
}

// Web.rs - Part 4a: start_web_app (detection, command building, spawning)
/// Start a Python web application
async fn start_web_app(
    State(state): State<WebAppState>,
    Json(request): Json<StartWebAppRequest>,
) -> Result<Response, (StatusCode, String)> {
    let app_file = PathBuf::from(&request.app_file);
    let port = request.port.unwrap_or(5000);
    let host = request
        .host
        .clone()
        .unwrap_or_else(|| "127.0.0.1".to_string());
    let python = crate::find_python_command().map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("no Python interpreter available: {}", e),
        )
    })?;
    let working_dir = request
        .working_dir
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_default());

    let app_path = if app_file.is_absolute() {
        app_file
    } else {
        working_dir.join(&app_file)
    };

    if !app_path.exists() {
        return Err((
            StatusCode::NOT_FOUND,
            format!("App file not found: {}", app_path.display()),
        ));
    }

    // Detect framework if not specified
    let framework = match request.framework {
        Some(f) => f,
        None => {
            let code = fs::read_to_string(&app_path).await.map_err(|e| {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("read file: {}", e),
                )
            })?;
            let detect_req = DetectRequest {
                code,
                filename: Some(
                    app_path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("app.py")
                        .to_string(),
                ),
            };
            let info = detect_framework(Json(detect_req)).await?.0;
            info.framework
        }
    };

    let app_variable = request.app_variable.as_deref().unwrap_or("app").to_string();

    // Check if port already in use
    {
        let apps = state.apps.lock().map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "state lock failed".to_string(),
            )
        })?;
        for app in apps.values() {
            if app.port == port {
                return Err((
                    StatusCode::CONFLICT,
                    format!("Port {} already in use", port),
                ));
            }
        }
    }

    // Build start command based on framework
    let (command, args, env_vars) = match &framework {
        WebFramework::Flask => {
            let code = fs::read_to_string(&app_path).await.map_err(|e| {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("read file: {}", e),
                )
            })?;
            let app_var = if code.contains("application =") {
                "application"
            } else {
                "app"
            };
            let stem = app_path.file_stem().unwrap().to_string_lossy();
            (
                python.clone(),
                vec![
                    "-m".into(),
                    "flask".into(),
                    "--app".into(),
                    format!("{}:{}", stem, app_var),
                    "--host".into(),
                    host.clone().into(),
                    "--port".into(),
                    port.to_string(),
                ],
                vec![(
                    "FLASK_APP".to_string(),
                    app_path.file_name().unwrap().to_string_lossy().to_string(),
                )],
            )
        }
        WebFramework::FastAPI => {
            let stem = app_path.file_stem().unwrap().to_string_lossy();
            (
                python.clone(),
                vec![
                    "-m".into(),
                    "uvicorn".into(),
                    format!("{}:{}", stem, app_variable),
                    "--host".into(),
                    host.clone().into(),
                    "--port".into(),
                    port.to_string(),
                ],
                vec![("PORT".into(), port.to_string())],
            )
        }
        WebFramework::Django => (
            python.clone(),
            vec![
                "manage.py".into(),
                "runserver".into(),
                format!("{}:{}", host, port),
            ],
            vec![("PORT".into(), port.to_string())],
        ),
        WebFramework::Unknown => {
            return Err((
                StatusCode::BAD_REQUEST,
                "Could not detect web framework. Specify framework manually.".to_string(),
            ));
        }
    };

    let mut cmd = StdCommand::new(&command);
    cmd.args(&args)
        .current_dir(&working_dir)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());

    for (key, value) in &env_vars {
        cmd.env(key, value);
    }

    let mut child = cmd.spawn().map_err(|e| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed to start: {}", e),
        )
    })?;

    let process_id = child.id();

    // Verify the application is reachable over real HTTP before reporting success.
    if !wait_for_http_sync(&host, port, Duration::from_secs(20)) {
        let _ = child.kill();
        let stderr = child
            .stderr
            .take()
            .map(|mut s| {
                use std::io::Read;
                let mut buf = String::new();
                s.read_to_string(&mut buf).ok();
                buf
            })
            .unwrap_or_default();
        return Err((
            StatusCode::BAD_GATEWAY,
            format!(
                "{} application on {}:{} did not become reachable over HTTP: {}",
                framework_str(&framework),
                host,
                port,
                stderr
            ),
        ));
    }

    // Web.rs - Part 4b: start_web_app continuation (storing app, returning response)
    // Store running app
    let app_key = format!("{}:{}", app_path.display(), port);
    let running_app = RunningWebApp {
        process_id: Some(process_id),
        framework: framework.clone(),
        app_file: app_path.clone(),
        port,
        working_dir: working_dir.clone(),
        started_at: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs(),
    };

    {
        let mut apps = state.apps.lock().map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "state lock failed".to_string(),
            )
        })?;
        apps.insert(app_key.clone(), running_app);
    }
    {
        let mut children = state.children.lock().map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "state lock failed".to_string(),
            )
        })?;
        children.insert(app_key, process_id);
    }

    let url = format!("http://{}:{}", host, port);

    Ok((
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/json")],
        Json(WebAppResponse {
            success: true,
            message: format!(
                "{} application started on {}",
                framework_str(&framework),
                url
            ),
            framework: Some(framework_str(&framework).to_string()),
            port: Some(port),
            url: Some(url),
        }),
    )
        .into_response())
}

/// Get status of running web apps
async fn web_app_status(
    State(state): State<WebAppState>,
) -> Result<Response, (StatusCode, String)> {
    let apps = state.apps.lock().map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "state lock failed".to_string(),
        )
    })?;

    let app_list: Vec<_> = apps
        .values()
        .map(|app| {
            serde_json::json!({
                "framework": format!("{:?}", app.framework),
                "app_file": app.app_file.to_string_lossy(),
                "port": app.port,
                "running": true,
            })
        })
        .collect();

    Ok((
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/json")],
        Json(serde_json::json!({
            "running_apps": app_list,
            "count": app_list.len(),
        })),
    )
        .into_response())
}

/// Stop a running web app
async fn stop_web_app(
    State(state): State<WebAppState>,
    Query(query): Query<HashMap<String, String>>,
) -> Result<Response, (StatusCode, String)> {
    let port: u16 = query
        .get("port")
        .and_then(|p| p.parse().ok())
        .ok_or_else(|| {
            (
                StatusCode::BAD_REQUEST,
                "port parameter is required".to_string(),
            )
        })?;

    let mut apps = state.apps.lock().map_err(|_| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "state lock failed".to_string(),
        )
    })?;

    let key_to_remove: Option<String> = apps
        .iter()
        .find(|(_, app)| app.port == port)
        .map(|(k, _)| k.clone());

    if let Some(key) = key_to_remove {
        apps.remove(&key);
        let mut children = state.children.lock().map_err(|_| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "state lock failed".to_string(),
            )
        })?;
        if let Some(pid) = children.remove(&key) {
            if cfg!(windows) {
                let _ = StdCommand::new("taskkill")
                    .args(["/F", "/PID", &pid.to_string()])
                    .status();
            } else {
                let _ = StdCommand::new("kill")
                    .args(["-9", &pid.to_string()])
                    .status();
            }
        }
    }

    Ok((
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/json")],
        Json(serde_json::json!({
            "success": true,
            "message": format!("Stopped app on port {}", port),
        })),
    )
        .into_response())
}

/// Poll a host:port over real HTTP until it responds or `timeout` elapses.
///
/// Performs an actual HTTP GET and inspects the status line, so a bare TCP
/// open (e.g. a firewall black hole) is not mistaken for a running app.
fn wait_for_http_sync(host: &str, port: u16, timeout: Duration) -> bool {
    let deadline = std::time::Instant::now() + timeout;
    let addr = format!("{}:{}", host, port);
    while std::time::Instant::now() < deadline {
        if let Ok(mut stream) = std::net::TcpStream::connect(&addr) {
            let request = format!(
                "GET / HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\r\n",
                host
            );
            if stream.write_all(request.as_bytes()).is_ok() {
                let mut buf = [0u8; 512];
                if stream.read(&mut buf).is_ok() {
                    let text = String::from_utf8_lossy(&buf);
                    if text.starts_with("HTTP/") {
                        return true;
                    }
                }
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    false
}

pub fn framework_str(framework: &WebFramework) -> &'static str {
    match framework {
        WebFramework::Flask => "Flask",
        WebFramework::FastAPI => "FastAPI",
        WebFramework::Django => "Django",
        WebFramework::Unknown => "Unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn state_is_send_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<WebAppState>();
    }

    #[test]
    fn detect_flask_import_and_app() {
        let code = "from flask import Flask\napp = Flask(__name__)\n";
        let d = detect_framework_from_source(code);
        assert_eq!(d.framework, WebFramework::Flask);
        assert!(d.used_in_source);
        assert!(!d.declared_dependency);
        assert_eq!(d.app_variable.as_deref(), Some("app"));
        assert!(d.confidence > 0.9);
    }

    #[test]
    fn detect_flask_import_only() {
        let code = "from flask import Flask\n";
        let d = detect_framework_from_source(code);
        assert_eq!(d.framework, WebFramework::Flask);
        assert!(d.used_in_source);
        assert!(d.confidence > 0.7);
    }

    #[test]
    fn detect_flask_via_flask_import() {
        let code = "import flask\napp = flask.Flask(__name__)\n";
        let d = detect_framework_from_source(code);
        assert_eq!(d.framework, WebFramework::Flask);
        assert!(d.used_in_source);
    }

    #[test]
    fn detect_fastapi_import_and_app() {
        let code = "from fastapi import FastAPI\napp = FastAPI()\n";
        let d = detect_framework_from_source(code);
        assert_eq!(d.framework, WebFramework::FastAPI);
        assert!(d.used_in_source);
        assert_eq!(d.app_variable.as_deref(), Some("app"));
        assert!(d.confidence > 0.9);
    }

    #[test]
    fn detect_fastapi_import_only() {
        let code = "import fastapi\n";
        let d = detect_framework_from_source(code);
        assert_eq!(d.framework, WebFramework::FastAPI);
        assert!(d.used_in_source);
    }

    #[test]
    fn detect_fastapi_via_fastapi_import() {
        let code = "import fastapi\napp = fastapi.FastAPI()\n";
        let d = detect_framework_from_source(code);
        assert_eq!(d.framework, WebFramework::FastAPI);
        assert!(d.used_in_source);
    }

    #[test]
    fn detect_django_wsgi() {
        let code = "from django.core.wsgi import get_wsgi_application\napplication = get_wsgi_application()\n";
        let d = detect_framework_from_source(code);
        assert_eq!(d.framework, WebFramework::Django);
        assert!(d.used_in_source);
    }

    #[test]
    fn detect_django_asgi() {
        let code = "from django.core.asgi import get_asgi_application\napplication = get_asgi_application()\n";
        let d = detect_framework_from_source(code);
        assert_eq!(d.framework, WebFramework::Django);
        assert!(d.used_in_source);
    }

    #[test]
    fn detect_django_import_only() {
        let code = "import django\n";
        let d = detect_framework_from_source(code);
        assert_eq!(d.framework, WebFramework::Django);
        assert!(d.used_in_source);
    }

    #[test]
    fn flask_in_comment_is_not_detected() {
        let code = "# This uses flask but we don't import it\nprint(\"hello\")\n";
        let d = detect_framework_from_source(code);
        assert_eq!(d.framework, WebFramework::Unknown);
        assert!(!d.used_in_source);
    }

    #[test]
    fn flask_variable_name_is_not_detected() {
        let code = "flask = 42\nprint(flask)\n";
        let d = detect_framework_from_source(code);
        assert_eq!(d.framework, WebFramework::Unknown);
        assert!(!d.used_in_source);
    }

    #[test]
    fn django_urlpatterns_in_comment_is_not_detected() {
        let code = "# urlpatterns = []\nprint(\"hello\")\n";
        let d = detect_framework_from_source(code);
        assert_eq!(d.framework, WebFramework::Unknown);
        assert!(!d.used_in_source);
    }

    #[test]
    fn no_framework_detected() {
        let code = "print(\"hello world\")\nx = 1 + 2\n";
        let d = detect_framework_from_source(code);
        assert_eq!(d.framework, WebFramework::Unknown);
        assert!(!d.used_in_source);
        assert_eq!(d.confidence, 0.0);
    }

    #[test]
    fn source_usage_beats_declared_dependency() {
        let files = vec![
            ProjectFile {
                path: std::path::PathBuf::from("app.py"),
                content: "from flask import Flask\napp = Flask(__name__)\n".to_string(),
            },
            ProjectFile {
                path: std::path::PathBuf::from("requirements.txt"),
                content: "django==4.0\nfastapi==0.100\n".to_string(),
            },
        ];
        let d = detect_project_framework(&files);
        assert_eq!(d.framework, WebFramework::Flask);
        assert!(d.used_in_source);
        assert!(d.declared_dependency);
    }

    #[test]
    fn declared_dependency_only_no_source() {
        let files = vec![
            ProjectFile {
                path: std::path::PathBuf::from("app.py"),
                content: "print(\"hello\")\n".to_string(),
            },
            ProjectFile {
                path: std::path::PathBuf::from("requirements.txt"),
                content: "flask==3.0\n".to_string(),
            },
        ];
        let d = detect_project_framework(&files);
        assert_eq!(d.framework, WebFramework::Unknown);
        assert!(!d.used_in_source);
        assert!(d.declared_dependency);
    }

    #[test]
    fn no_python_files() {
        let files = vec![ProjectFile {
            path: std::path::PathBuf::from("README.md"),
            content: "# Hello\n".to_string(),
        }];
        let d = detect_project_framework(&files);
        assert_eq!(d.framework, WebFramework::Unknown);
        assert!(!d.used_in_source);
    }

    #[test]
    fn merge_declared_dependencies_adds_metadata() {
        let d = FrameworkDetection {
            framework: WebFramework::Unknown,
            confidence: 0.0,
            app_file: None,
            app_variable: None,
            used_in_source: false,
            declared_dependency: false,
            reasons: vec!["no source".to_string()],
        };
        let files = vec![ProjectFile {
            path: std::path::PathBuf::from("requirements.txt"),
            content: "fastapi==0.100\n".to_string(),
        }];
        let d = merge_declared_dependencies(d, &files);
        assert!(d.declared_dependency);
        assert!(d
            .reasons
            .iter()
            .any(|r| r.contains("FastAPI declared in project metadata")));
    }

    #[test]
    fn framework_info_from_detection() {
        let detection = FrameworkDetection {
            framework: WebFramework::Flask,
            confidence: 0.95,
            app_file: Some("app.py".to_string()),
            app_variable: Some("app".to_string()),
            used_in_source: true,
            declared_dependency: true,
            reasons: vec!["flask imported".to_string()],
        };
        let info: FrameworkInfo = FrameworkInfo::from(&detection);
        assert_eq!(info.framework, WebFramework::Flask);
        assert_eq!(info.confidence, 0.95);
        assert_eq!(info.app_variable.as_deref(), Some("app"));
        assert!(info.used_in_source);
        assert!(info.declared_dependency);
        assert!(info.needs_requirements);
    }
}
