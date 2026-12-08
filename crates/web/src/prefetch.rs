//! Bajar el editor por adelantado.
//!
//! El editor vive en la dirección de la tienda (`tienda.mkr.com.ar`), otra
//! dirección que el panel, así que el navegador no tiene guardado nada de él:
//! al tocar «Diseño» tenía que bajar el programa de la página (1,2 MB), el del
//! editor (0,9 MB) y un centenar de trocitos. Mientras alguien mira el panel,
//! estas direcciones se piden en segundo plano (`<link rel="prefetch">`, con
//! la prioridad más baja) y al tocar «Diseño» ya están guardadas.

use leptos::prelude::*;

/// Dónde está la carpeta `pkg` (la guarda el servidor al arrancar).
#[cfg(feature = "ssr")]
static PKG_DIR: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

#[cfg(feature = "ssr")]
pub fn init(pkg_dir: impl Into<std::path::PathBuf>) {
    let _ = PKG_DIR.set(pkg_dir.into());
}

/// Lo que hay en `/pkg` cuando se compiló con `--split`: el programa principal,
/// la parte propia de cada pantalla que se baja aparte y los trocitos que
/// comparten (`__wasm_split.js` anota cada uno con las pantallas que lo usan).
#[cfg(feature = "ssr")]
struct Manifest {
    /// Programa principal, su `.js` y su `.css` (con el hash en el nombre).
    main: Vec<String>,
    /// `__wasm_split.<hash>.js`.
    split_js: String,
    /// (nombre de la pantalla, archivo propio), p. ej. `("editor_route_view", …)`.
    own: Vec<(String, String)>,
    /// (archivo del trocito, pantallas que lo usan).
    chunks: Vec<(String, String)>,
}

#[cfg(feature = "ssr")]
fn manifest() -> Option<&'static Manifest> {
    use std::sync::OnceLock;
    static M: OnceLock<Option<Manifest>> = OnceLock::new();
    M.get_or_init(|| PKG_DIR.get().and_then(|d| scan(d))).as_ref()
}

#[cfg(feature = "ssr")]
fn scan(pkg: &std::path::Path) -> Option<Manifest> {
    let names: Vec<String> = std::fs::read_dir(pkg)
        .ok()?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    let find = |pre: &str, post: &str| {
        names
            .iter()
            .find(|n| n.starts_with(pre) && n.ends_with(post) && !n.contains("split"))
            .cloned()
    };
    let split_js = names
        .iter()
        .find(|n| n.starts_with("__wasm_split.") && n.ends_with(".js"))?
        .clone();
    let main = [
        find("marketplace.", ".wasm"),
        find("marketplace.", ".js"),
        find("marketplace.", ".css"),
    ]
    .into_iter()
    .flatten()
    .collect();
    // `split___editor_route_view_123.<hash>.wasm` → `editor_route_view`.
    let own = names
        .iter()
        .filter(|n| n.ends_with(".wasm"))
        .filter_map(|n| {
            let stem = n.strip_prefix("split___")?.split('.').next()?;
            let (name, _) = stem.rsplit_once('_')?;
            Some((name.to_string(), n.clone()))
        })
        .collect();
    let js = std::fs::read_to_string(pkg.join(&split_js)).ok()?;
    let mut users = String::new();
    let mut chunks = vec![];
    for line in js.lines() {
        let line = line.trim();
        if line.starts_with("/*") {
            users = line.to_string();
        } else if let Some(rest) = line.split("new URL(\"./").nth(1) {
            if let Some(file) = rest.split('"').next() {
                if file.ends_with(".wasm") && names.iter().any(|n| n == file) {
                    chunks.push((file.to_string(), users.clone()));
                }
            }
        }
    }
    Some(Manifest {
        main,
        split_js,
        own,
        chunks,
    })
}

#[cfg(feature = "ssr")]
impl Manifest {
    /// La parte propia de cada pantalla pedida y los trocitos que usa.
    fn parts(&self, screens: &[&str]) -> Vec<String> {
        let mut out = vec![];
        for screen in screens {
            if let Some((_, file)) = self.own.iter().find(|(n, _)| n == screen) {
                out.push(file.clone());
            }
            let tag = format!("__{screen}_");
            out.extend(
                self.chunks
                    .iter()
                    .filter(|(_, users)| users.contains(&tag))
                    .map(|(f, _)| f.clone()),
            );
        }
        out.sort();
        out.dedup();
        out
    }
}

/// Qué pantallas (cortes de `__wasm_split.js`) baja cada dirección.
#[cfg(feature = "ssr")]
fn screens_of(path: &str) -> Vec<&'static str> {
    let path = path.trim_end_matches('/');
    match path {
        "/editor" => vec!["editor_route_view"],
        "/entrar" => vec!["sign_in_route_view"],
        "/cuenta" => vec!["account_route_view"],
        "/mis-fotos" => vec!["photos_route_view"],
        "/comprar" | "/terminos" | "/privacidad" | "/arrepentimiento" | "/entrar/pase" => {
            vec!["shop_route_view"]
        }
        p if p.starts_with("/pedido/") || p.starts_with("/mi-cuenta") => vec!["shop_route_view"],
        p => {
            let Some(rest) = p.strip_prefix("/tienda/") else {
                return vec![];
            };
            let mut parts = rest.split('/');
            let _slug = parts.next();
            let page = match (parts.next(), parts.next()) {
                (None, _) => "home_route_view",
                (Some("productos"), None) => "products_route_view",
                (Some("productos"), Some(_)) => "product_edit_route_view",
                (Some("pedidos"), _) => "orders_route_view",
                (Some("cobros"), _) => "payments_route_view",
                (Some("cupones"), _) => "coupons_route_view",
                (Some("ventas"), _) => "sales_route_view",
                (Some("datos"), _) => "store_info_route_view",
                _ => return vec!["panel_layout_route_view"],
            };
            vec!["panel_layout_route_view", page]
        }
    }
}

/// `<link rel="preload">` de lo que va a bajar esta pantalla, para que el
/// navegador lo pida junto con el programa principal en vez de esperar a que
/// este arranque. Va en el `<head>` que arma el servidor (no se hidrata).
/// `None` si la pantalla no baja nada aparte o no se compiló con `--split`.
pub fn route_preload() -> Option<impl IntoView> {
    #[cfg(feature = "ssr")]
    {
        let parts = use_context::<http::request::Parts>()?;
        let m = manifest()?;
        let files = m.parts(&screens_of(parts.uri.path()));
        if files.is_empty() {
            return None;
        }
        Some(
            files
                .into_iter()
                .map(|f| {
                    leptos::html::link()
                        .rel("preload")
                        .href(format!("/pkg/{f}"))
                        .r#as("fetch")
                        .crossorigin("anonymous")
                        // Que no le quiten ancho de banda a la hoja de estilos
                        // ni a la imagen principal (guía optimize-preload-priority).
                        .attr("fetchpriority", "low")
                })
                .collect_view(),
        )
    }
    #[cfg(not(feature = "ssr"))]
    {
        None::<()>
    }
}

/// Nombres (dentro de `/pkg`) de lo que necesita el editor: el programa
/// principal, su `.js` y su `.css`, la parte del editor y los trocitos que
/// comparte con el panel. Vacío si no se compiló con `--split`.
#[cfg(feature = "ssr")]
fn editor_files() -> Vec<String> {
    let Some(m) = manifest() else {
        return vec![];
    };
    let mut out = m.main.clone();
    out.push(m.split_js.clone());
    out.extend(m.parts(&["editor_route_view"]));
    out
}

/// Direcciones completas (en la dirección de la tienda `slug`) de lo que baja
/// el editor. Vacío si no hay nada que adelantar.
#[server]
pub async fn editor_prefetch_urls(slug: String) -> Result<Vec<String>, ServerFnError> {
    let user = crate::auth::current_user().await?;
    if user.is_none() {
        return Ok(vec![]);
    }
    let base = crate::stores::store_url(&slug);
    Ok(editor_files()
        .iter()
        .map(|f| format!("{base}/pkg/{f}"))
        .collect())
}

/// En el panel, de a poco y solo en computadora: pide las direcciones del
/// editor y le dice al navegador que las baje cuando esté libre. No hace nada
/// en el celular (el editor es solo de computadora), con «ahorro de datos» ni
/// con conexión lenta.
#[component]
pub fn EditorPrefetch(slug: Signal<String>) -> impl IntoView {
    let started = RwSignal::new(false);
    Effect::new(move |_| {
        if started.get_untracked() {
            return;
        }
        started.set(true);
        let slug = slug.get_untracked();
        set_timeout(
            move || {
                if !worth_it() {
                    return;
                }
                leptos::task::spawn_local(async move {
                    if let Ok(urls) = editor_prefetch_urls(slug).await {
                        add_links(&urls);
                    }
                });
            },
            std::time::Duration::from_secs(3),
        );
    });
}

/// Computadora (800 px o más), sin ahorro de datos y sin red 2G (con 3G sí:
/// va con la prioridad más baja y cede ante lo que el usuario toca).
fn worth_it() -> bool {
    let wide = window()
        .match_media("(min-width: 800px)")
        .ok()
        .flatten()
        .is_some_and(|m| m.matches());
    let slow = js_sys::Reflect::get(&window().navigator(), &"connection".into())
        .ok()
        .filter(|c| c.is_object())
        .is_some_and(|c| {
            let get = |k: &str| js_sys::Reflect::get(&c, &k.into()).ok();
            get("saveData").and_then(|v| v.as_bool()) == Some(true)
                || get("effectiveType")
                    .and_then(|v| v.as_string())
                    .is_some_and(|t| matches!(t.as_str(), "slow-2g" | "2g"))
        });
    wide && !slow
}

fn add_links(urls: &[String]) {
    let doc = document();
    let Some(head) = doc.head() else { return };
    for url in urls {
        // Una sola vez por dirección.
        if head
            .query_selector(&format!("link[rel=prefetch][href=\"{url}\"]"))
            .ok()
            .flatten()
            .is_some()
        {
            continue;
        }
        if let Ok(link) = doc.create_element("link") {
            _ = link.set_attribute("rel", "prefetch");
            _ = link.set_attribute("href", url);
            _ = head.append_child(&link);
        }
    }
}
