//! Movimiento compartido por toda la app: el fundido de colores, lo que se
//! queda a la vista mientras sale y la espera antes de mostrar un skeleton.
//! Lo que es solo estilo (entradas y salidas) vive en `style/tailwind.css`.

use leptos::prelude::*;
use std::time::Duration;

/// Cuánto se queda la pantalla anterior antes de que aparezca un skeleton.
pub const SKELETON_AFTER: Duration = Duration::from_millis(600);

/// Lo que tarda en salir un dialog o un aviso; un poco más que su CSS.
const EXIT: Duration = Duration::from_millis(350);

/// Funde los colores de antes con los de `change` (el modo oscuro). Solo para
/// cambios que dejan cada cosa en su lugar: la foto de antes se superpone con
/// la de después, y si algo se movió los textos se ven encimados. Sin View
/// Transitions o con «menos movimiento» se aplica sin animar. El script es
/// `window.mkFade` (ver `web::shell`).
pub fn fade_colors(change: impl FnOnce() + 'static) {
    leptos::task::spawn_local(async move {
        wait_snapshot().await;
        change();
    });
}

/// Espera a que el navegador guarde la imagen de ahora. Solo en el navegador.
async fn wait_snapshot() {
    #[cfg(target_arch = "wasm32")]
    {
        use leptos::wasm_bindgen::{JsCast, JsValue};
        let Some(window) = web_sys::window() else {
            return;
        };
        let promise = js_sys::Reflect::get(&window, &JsValue::from_str("mkFade"))
            .ok()
            .and_then(|f| f.dyn_into::<js_sys::Function>().ok())
            .and_then(|f| f.call0(&window).ok())
            .and_then(|p| p.dyn_into::<js_sys::Promise>().ok());
        if let Some(promise) = promise {
            _ = wasm_bindgen_futures::JsFuture::from(promise).await;
        }
    }
}

/// Un contador que parpadea cada vez que cambia, sin cambiar de caja.
#[component]
pub fn Bump(#[prop(into)] value: Signal<String>) -> impl IntoView {
    view! {
        <For each=move || [value.get()] key=String::clone let:text>
            <span class="mk-bump">{text}</span>
        </For>
    }
}

/// Cambia un ícono (o un símbolo) por otro girando y fundiendo, en la misma
/// caja: `key` decide cuál se ve y cada cambio de `key` vuelve a armar el
/// contenido, que entra con `.mk-morph`. Ver `children` como lo que se pinta.
#[component]
pub fn Morph(#[prop(into)] key: Signal<bool>, children: ChildrenFn) -> impl IntoView {
    view! {
        <For each=move || [key.get()] key=|k| *k let:_k>
            <span class="mk-morph">{children()}</span>
        </For>
    }
}

/// `true` recién cuando `source` lleva `after` seguido en `true`.
pub fn delayed(source: impl Into<Signal<bool>>, after: Duration) -> Signal<bool> {
    let source = source.into();
    let late = RwSignal::new(false);
    let turn = StoredValue::new(0u32);
    Effect::new(move |_| {
        let on = source.get();
        turn.update_value(|t| *t = t.wrapping_add(1));
        let mine = turn.get_value();
        if on {
            set_timeout(
                move || {
                    if turn.try_get_value() == Some(mine) {
                        _ = late.try_set(true);
                    }
                },
                after,
            );
        } else {
            late.set(false);
        }
    });
    late.into()
}

/// Lo último que hubo en `source`, retenido mientras dura la salida: el
/// segundo valor es `true` cuando ya se fue y solo queda animar. Sin esto el
/// contenido desaparece antes que su caja y queda un cuadro vacío.
pub fn lingering<T>(
    source: impl Fn() -> Option<T> + Send + Sync + 'static,
) -> Signal<Option<(T, bool)>>
where
    T: Clone + Send + Sync + 'static,
{
    let held = RwSignal::new(untrack(&source).map(|v| (v, false)));
    let turn = StoredValue::new(0u32);
    Effect::new(move |_| {
        turn.update_value(|t| *t = t.wrapping_add(1));
        let mine = turn.get_value();
        match source() {
            Some(v) => held.set(Some((v, false))),
            None => {
                if held.with_untracked(Option::is_none) {
                    return;
                }
                held.update(|h| {
                    if let Some(h) = h {
                        h.1 = true;
                    }
                });
                set_timeout(
                    move || {
                        if turn.try_get_value() == Some(mine) {
                            _ = held.try_set(None);
                        }
                    },
                    EXIT,
                );
            }
        }
    });
    held.into()
}
