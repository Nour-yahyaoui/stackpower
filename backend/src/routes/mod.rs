use crate::{db::Store, workflows};
use actix_web::{web, HttpResponse, Responder};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

fn error(e: impl ToString) -> HttpResponse {
    HttpResponse::InternalServerError().json(json!({"error":e.to_string()}))
}
fn get_item(store: &Store, collection: &str, id: &str) -> Result<Option<Value>, String> {
    Ok(store
        .list(collection)?
        .into_iter()
        .find(|v| v.get("id").and_then(Value::as_str) == Some(id)))
}
async fn health() -> impl Responder {
    HttpResponse::Ok().json(json!({"status":"ok","demo_mode":true}))
}
async fn meta(store: web::Data<Store>) -> HttpResponse {
    match (store.list("memory"),store.list("workflows")) {
        (Ok(m),Ok(w)) => HttpResponse::Ok().json(json!({"app_name":"StackPower","version":"0.1.0","demo_mode":true,"memory_items":m.len(),"workflows":w.len(),"gmail_connected":false,"features":{"email_sending":false,"workflow_execution":false}})),
        (Err(e),_)|(_,Err(e)) => error(e),
    }
}
#[derive(Deserialize)]
struct Search {
    q: Option<String>,
}
async fn list(
    store: web::Data<Store>,
    collection: web::Path<String>,
    query: web::Query<Search>,
) -> HttpResponse {
    let collection = collection.into_inner();
    if !["memory", "workflows"].contains(&collection.as_str()) {
        return HttpResponse::NotFound().finish();
    }
    match store.list(&collection) {
        Ok(items) => {
            let q = query.q.as_deref().unwrap_or("").to_lowercase();
            HttpResponse::Ok().json(
                items
                    .into_iter()
                    .filter(|v| v.to_string().to_lowercase().contains(&q))
                    .collect::<Vec<_>>(),
            )
        }
        Err(e) => error(e),
    }
}
async fn create(
    store: web::Data<Store>,
    collection: web::Path<String>,
    body: web::Json<Value>,
) -> HttpResponse {
    let collection = collection.into_inner();
    if !["memory", "workflows"].contains(&collection.as_str()) {
        return HttpResponse::NotFound().finish();
    }
    let mut value = body.into_inner();
    let Some(object) = value.as_object_mut() else {
        return HttpResponse::BadRequest().json(json!({"error":"Expected an object"}));
    };
    let id = Uuid::new_v4().to_string();
    object.insert("id".into(), json!(id));
    if collection == "workflows" {
        if let Err(e) = workflows::validate(&value) {
            return HttpResponse::BadRequest().json(json!({"error":e}));
        }
    }
    match store.put(&collection, &id, &value) {
        Ok(()) => HttpResponse::Created().json(value),
        Err(e) => error(e),
    }
}
async fn get(store: web::Data<Store>, path: web::Path<(String, String)>) -> HttpResponse {
    let (collection, id) = path.into_inner();
    match get_item(&store, &collection, &id) {
        Ok(Some(v)) => HttpResponse::Ok().json(v),
        Ok(None) => HttpResponse::NotFound().finish(),
        Err(e) => error(e),
    }
}
async fn patch(
    store: web::Data<Store>,
    path: web::Path<(String, String)>,
    body: web::Json<Value>,
) -> HttpResponse {
    let (collection, id) = path.into_inner();
    if !["memory", "workflows"].contains(&collection.as_str()) {
        return HttpResponse::NotFound().finish();
    }
    let mut value = match get_item(&store, &collection, &id) {
        Ok(Some(v)) => v,
        Ok(None) => return HttpResponse::NotFound().finish(),
        Err(e) => return error(e),
    };
    let (Some(target), Some(changes)) = (value.as_object_mut(), body.as_object()) else {
        return HttpResponse::BadRequest().json(json!({"error":"Expected an object"}));
    };
    for (k, v) in changes {
        if k != "id" {
            target.insert(k.clone(), v.clone());
        }
    }
    if collection == "workflows" {
        if let Err(e) = workflows::validate(&value) {
            return HttpResponse::BadRequest().json(json!({"error":e}));
        }
    }
    match store.put(&collection, &id, &value) {
        Ok(()) => HttpResponse::Ok().json(value),
        Err(e) => error(e),
    }
}
async fn delete(store: web::Data<Store>, path: web::Path<(String, String)>) -> HttpResponse {
    let (collection, id) = path.into_inner();
    if !["memory", "workflows"].contains(&collection.as_str()) {
        return HttpResponse::NotFound().finish();
    }
    match store.delete(&collection, &id) {
        Ok(true) => HttpResponse::NoContent().finish(),
        Ok(false) => HttpResponse::NotFound().finish(),
        Err(e) => error(e),
    }
}
async fn gmail_status() -> impl Responder {
    HttpResponse::Ok().json(json!({"connected":false,"demo_mode":true,"message":"Gmail OAuth is not implemented; email is not sent."}))
}
async fn gmail_send() -> impl Responder {
    HttpResponse::Forbidden().json(json!({"error":"Email sending is disabled in this demo."}))
}
async fn chat(body: web::Json<Value>, store: web::Data<Store>) -> HttpResponse {
    let q = body
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_lowercase();
    let memories = match store.list("memory") {
        Ok(m) => m,
        Err(e) => return error(e),
    };
    let matches: Vec<_> = memories
        .into_iter()
        .filter(|v| {
            q.split_whitespace()
                .any(|word| word.len() > 3 && v.to_string().to_lowercase().contains(word))
        })
        .take(5)
        .collect();
    let answer = if matches.is_empty() {
        "Aucune information fiable trouvée dans la mémoire. Le prototype API ne lit pas encore les fichiers.".to_string()
    } else {
        matches
            .iter()
            .filter_map(|v| v.get("content").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join(" ")
    };
    HttpResponse::Ok().json(json!({"answer":answer,"sources":matches,"tool_calls":["memory.search"],"confidence":"low","requires_approval":false,"mode":"offline"}))
}
pub fn configure(cfg: &mut web::ServiceConfig) {
    cfg.route("/health", web::get().to(health))
        .route("/meta", web::get().to(meta))
        .route("/gmail/status", web::get().to(gmail_status))
        .route("/gmail/send", web::post().to(gmail_send))
        .route("/agent/chat", web::post().to(chat))
        .route("/{collection}", web::get().to(list))
        .route("/{collection}", web::post().to(create))
        .route("/{collection}/{id}", web::get().to(get))
        .route("/{collection}/{id}", web::patch().to(patch))
        .route("/{collection}/{id}", web::delete().to(delete));
}
