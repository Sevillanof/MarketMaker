//! Announcement: props, campos del inspector, diseños, límites de tamaño y contenido de ejemplo.

use super::*;
use serde::{Deserialize, Serialize};

/// Franja fina con un mensaje corto (diseños: franja directa, etiqueta suave,
/// nota enmarcada). Todo se edita: texto, etiqueta, enlace, colores y alto.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct AnnouncementProps {
    pub message: String,
    /// Etiqueta chica junto al mensaje (se ve en el diseño «Etiqueta suave»).
    pub tag: String,
    pub show_tag: bool,
    /// Texto del enlace, aparte del mensaje. Vacío: todo el mensaje es el
    /// enlace (como en las barras de antes).
    pub link_label: String,
    /// A dónde lleva la barra al tocarla. Vacío: no es un enlace.
    pub href: String,
    /// `center` o `left`.
    pub align: String,
    /// Alto de la barra: relleno de arriba y abajo, en píxeles.
    pub pad: i64,
    /// Color de fondo propio (`#rrggbb`); vacío, el del tema.
    pub bg: String,
    /// Color del texto propio (`#rrggbb`); vacío, el del tema.
    pub ink: String,
}

impl Default for AnnouncementProps {
    fn default() -> Self {
        Self {
            message: "Envíos a todo el país · 3 cuotas sin interés".to_string(),
            tag: "Novedades".to_string(),
            show_tag: true,
            link_label: String::new(),
            href: String::new(),
            align: "center".to_string(),
            pad: 12,
            bg: String::new(),
            ink: String::new(),
        }
    }
}

const BAR_ALIGN_OPTIONS: &[(&str, &str)] = &[("center", "Centrado"), ("left", "A la izquierda")];

pub(super) const ANNOUNCEMENT_FIELDS: &[Field] = &[
    field("message", "Mensaje", text(120)),
    field("tag", "Texto de la etiqueta", text(20)),
    field("link_label", "Texto del enlace", text(30)),
    field("href", "Destino del enlace", FieldKind::Url),
    field(
        "align",
        "Alineación",
        FieldKind::Select {
            options: BAR_ALIGN_OPTIONS,
        },
    ),
];

/// Fin de una cuenta regresiva nueva: `days` días después de `unix_secs`, a
/// las 23:59, como lo da `<input type="datetime-local">` (`2026-11-27T23:59`).
/// Con una fecha fija en los valores de ejemplo, desde ese día todas las
/// cuentas regresivas nuevas nacían terminadas.
pub fn countdown_end(unix_secs: i64, days: i64) -> String {
    // Días desde 1970 → fecha civil (algoritmo de Howard Hinnant).
    let z = unix_secs.div_euclid(86_400) + days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}T23:59")
}

/// Los diseños que ofrece el widget: (número, nombre, descripción).
pub(super) const DESIGNS: &[(u8, &str, &str)] = &[
    (
        1,
        "Franja directa",
        "Un mensaje centrado con el color principal",
    ),
    (
        2,
        "Etiqueta suave",
        "La información aparece junto a una pequeña etiqueta",
    ),
    (
        3,
        "Nota enmarcada",
        "Una superficie contenida con acento lateral",
    ),
];

/// Ancho y alto mínimos, máximos y por defecto.
pub(super) const LIMITS: SizeLimits = limits(24, 48, 4, 12, 48, 5);

/// Contenido de ejemplo, para que se vea bien sin configurar nada.
pub(super) fn example() -> Widget {
    Widget::Announcement(AnnouncementProps::default())
}

#[cfg(test)]
mod countdown_tests {
    use super::countdown_end;

    #[test]
    fn countdown_end_dates() {
        assert_eq!(countdown_end(0, 0), "1970-01-01T23:59");
        // 2026-11-20 12:00 UTC + 7 días
        assert_eq!(countdown_end(1_795_176_000, 7), "2026-11-27T23:59");
        // cruza el año y un 29 de febrero
        assert_eq!(countdown_end(1_795_176_000, 41), "2026-12-31T23:59");
        assert_eq!(countdown_end(1_795_176_000, 42), "2027-01-01T23:59");
        assert_eq!(countdown_end(1_826_798_400, 100), "2028-02-29T23:59");
    }
}
