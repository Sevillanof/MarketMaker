//! Publicar: la primera publicación y la revisión antes de publicar.

use super::*;

/// La primera publicación: la dirección de la tienda para copiarla,
/// compartirla por WhatsApp o abrirla.
#[component]
pub(crate) fn FirstPublish(open: RwSignal<bool>) -> impl IntoView {
    let dialog = NodeRef::<leptos::html::Dialog>::new();
    let url = window().location().origin().unwrap_or_default();
    let address = url
        .split_once("://")
        .map_or(url.clone(), |(_, a)| a.to_string());
    let copied = RwSignal::new(false);
    let share = format!(
        "https://wa.me/?text={}",
        share_encode(&format!("¡Ya está online mi tienda! Mirala acá: {url}"))
    );
    Effect::new(move |_| {
        if let Some(d) = dialog.get() {
            if !d.open() {
                _ = d.show_modal();
            }
        }
    });
    let url_copy = url.clone();
    view! {
        <dialog node_ref=dialog class="modal" closedby="any" aria-labelledby="mk-live-title"
            on:close=move |_| open.set(false)>
            <div class="modal-box max-w-lg p-8 text-center">
                <form method="dialog" class="absolute right-3 top-3">
                    <button class="btn btn-ghost btn-sm btn-circle" aria-label="Cerrar"><Icon name="close" class="h-4 w-4"/></button>
                </form>
                <div class="mx-auto grid size-14 place-items-center rounded-full bg-success/15 text-success" aria-hidden="true">
                    <Icon name="check" class="h-7 w-7"/>
                </div>
                <h2 id="mk-live-title" class="mt-3 text-2xl font-bold">"¡Tu tienda está en línea!"</h2>
                <p class="mt-1 text-base-content/75">"Ya la puede ver cualquiera. Compartí la dirección con tus clientes."</p>
                <div class="mt-5 flex gap-2">
                    <span class="flex min-w-0 grow items-center truncate rounded-field border border-base-300 bg-base-200 px-3 text-sm font-medium">{address}</span>
                    <button type="button" class="btn btn-outline" autofocus=true on:click=move |_| {
                        widgets::copy_text(&url_copy, move |ok| copied.set(ok));
                    }>{move || if copied.get() { "Copiada ✓" } else { "Copiar" }}</button>
                </div>
                <p class="sr-only" role="status">{move || if copied.get() { "Dirección copiada." } else { "" }}</p>
                <div class="mt-3 grid gap-2 sm:grid-cols-2">
                    <a class="btn btn-success" href=share target="_blank" rel="noopener">"Compartir por WhatsApp"</a>
                    <a class="btn btn-outline" href=url target="_blank" rel="noopener">
                        "Ver mi tienda"<Icon name="external" class="h-4 w-4"/><span class="sr-only">" (se abre en otra pestaña)"</span>
                    </a>
                </div>
                <p class="mt-5 text-sm text-base-content/65">"Los cambios que hagas desde ahora se ven cuando tocás Publicar de nuevo."</p>
                <form method="dialog" class="mt-2"><button class="btn btn-ghost btn-sm">"Seguir editando"</button></form>
            </div>
        </dialog>
    }
}

/// Texto para un enlace (`wa.me/?text=`): todo lo que no es letra, número
/// o `-_.~` va como `%XX`.
pub(crate) fn share_encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Ventana de antes de publicar: avisa que quedan textos de ejemplo, uno por
/// fila. Tocar una fila lleva a ese bloque (cambiando de página si hace falta).
#[component]
pub(crate) fn PublishCheck(
    items: Vec<domain::PlaceholderNode>,
    examples: usize,
    photos: usize,
    check: RwSignal<Option<Vec<domain::PlaceholderNode>>>,
    publish: Callback<()>,
) -> impl IntoView {
    let actions = expect_context::<Actions>();
    let dialog_ref = NodeRef::<leptos::html::Dialog>::new();
    Effect::new(move |_| {
        if let Some(d) = dialog_ref.get() {
            if !d.open() {
                _ = d.show_modal();
            }
        }
    });
    // Publicar sube todas las páginas: la que se está editando va primero.
    let mut items = items;
    let here = expect_context::<EditorState>().layer.get_untracked();
    items.sort_by_key(|i| i.layer != here);
    let n = items.len();
    let other_pages = items.iter().any(|i| i.layer != here);
    let first = items.first().map(|i| i.id.clone());
    let rows = items
        .into_iter()
        .map(|i| {
            let id = i.id.clone();
            view! {
                <li>
                    <button type="button"
                        class="flex w-full items-center gap-3 rounded-box border border-base-300 border-l-4 border-l-warning bg-base-100 px-3 py-2.5 text-left hover:bg-base-200"
                        on:click=move |_| { check.set(None); actions.go_to(&id); }>
                        <span class="shrink-0 text-sm"><b class="font-semibold">{i.widget}</b><span class="text-base-content/60">{format!(" · {}", i.place)}</span></span>
                        <span class="min-w-0 grow truncate text-sm text-base-content/60">{i.text.clone()}</span>
                        <Icon name="arrow-left" class="h-4 w-4 shrink-0 rotate-180 text-base-content/60"/>
                    </button>
                </li>
            }
        })
        .collect_view();
    // Sin textos pero con productos de ejemplo: se avisa en una línea.
    let title = if n == 0 && examples == 0 {
        if photos == 1 {
            "Queda 1 foto de muestra".to_string()
        } else {
            format!("Quedan {photos} fotos de muestra")
        }
    } else if n == 0 {
        if examples == 1 {
            "Queda 1 producto de ejemplo".to_string()
        } else {
            format!("Quedan {examples} productos de ejemplo")
        }
    } else if n == 1 {
        "Hay 1 texto sin cambiar".to_string()
    } else {
        format!("Hay {n} textos sin cambiar")
    };
    view! {
        <dialog node_ref=dialog_ref class="modal" aria-labelledby="mk-pc-title"
            on:close=move |_| check.set(None)>
            <div class="modal-box max-w-sm border-t-4 border-warning" role="alertdialog">
                <div class="mb-3 flex items-center gap-3">
                    <span class="grid h-9 w-9 shrink-0 place-items-center rounded-full bg-warning/20 text-warning">
                        <Icon name="alert" class="h-5 w-5"/>
                    </span>
                    <h2 id="mk-pc-title" class="text-lg font-extrabold">{title}</h2>
                </div>
                {other_pages.then(|| view! {
                    <p class="mb-2 text-sm text-base-content/75">"Publicar sube todas las páginas de tu tienda, por eso aparecen textos de otras."</p>
                })}
                // Con muchos textos, la lista se desplaza y la ventana entra en la pantalla.
                <ul class="-mx-1 flex max-h-[min(50vh,24rem)] flex-col gap-2 overflow-y-auto px-1 py-0.5">{rows}</ul>
                {(photos > 0 && (n > 0 || examples > 0)).then(|| view! {
                    <p class="mt-3 text-sm text-base-content/75">
                        {if photos == 1 { "También queda 1 foto de muestra.".to_string() } else { format!("También quedan {photos} fotos de muestra.") }}
                        " Para cambiarlas, tocá cada bloque con foto y elegí una tuya."
                    </p>
                })}
                {(n == 0 && examples == 0).then(|| view! {
                    <p class="text-sm text-base-content/75">"Son fotos de ejemplo que vienen con la plantilla. Para cambiarlas, tocá cada bloque con foto y elegí una tuya."</p>
                })}
                <div class="modal-action">
                    <button type="button" id="mk-publish-anyway" class="btn btn-ghost"
                        on:click=move |_| publish.run(())>"Publicar igual"</button>
                    {match first {
                        Some(id) => view! {
                            <button type="button" class="btn btn-primary" autofocus
                                on:click=move |_| { check.set(None); actions.go_to(&id); }>"Corregir"</button>
                        }.into_any(),
                        None => view! {
                            <button type="button" class="btn btn-primary" autofocus
                                on:click=move |_| check.set(None)>"Seguir editando"</button>
                        }.into_any(),
                    }}
                </div>
            </div>
            <form method="dialog" class="modal-backdrop"><button>"Cerrar"</button></form>
        </dialog>
    }
}
