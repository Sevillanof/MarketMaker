# Animaciones que rompían el diseño (PR #262)

Grabadas en cámara lenta (12 % de la velocidad), build de desarrollo local, Chromium.

| Video | Antes | Después |
|---|---|---|
| productos-filtrar | filas encimadas, textos superpuestos y huecos | la lista queda en su lugar y aparece fundida |
| panel-menu-y-pedidos | Inicio y Pedidos superpuestos al cambiar | entra solo la pantalla nueva |
| preguntas-frecuentes | el alto crecía de a poco y empujaba lo de abajo | alto final desde el primer cuadro, la respuesta se funde |
| contador-carrito | el contador cambiaba de caja | misma caja, parpadea |

## Problemas encontrados por pantalla

| Pantalla | Problema | Arreglo |
|---|---|---|
| Panel: Productos (filtrar), Pedidos, Cupones, carrito | filas encimadas y estiradas | sin View Transitions por renglón |
| Cambio de página (panel y tienda) | textos de dos pantallas superpuestos | sin fundido de fotos; entra la nueva |
| Tienda: preguntas frecuentes; editor y panel: secciones | alto animado, contenido recortado | solo opacidad |
| Editor: bloques | ancho, alto y relleno animados | solo posición |
| Contadores (carrito, Pedidos, menú del panel) | `inline-block` forzado pisaba la caja | sin cambiar `display` |
| Carrito, cuenta, pedido, menús flotantes | `translate: 0` en reposo | `none` |
| Toda la app | regla general pisaba transiciones de componentes | pasa a la capa `base` |
| Editor: panel lateral | contenido corrido 12 px al entrar | solo opacidad |

## Medición con el puente

- Antes: 68 casos, 524 diferencias (63 grupos).
- Después: 121 (avisos con reloj y estado de guardado); los 8 casos afectados, repetidos con la prueba ajustada: 0.
- Widgets en 3 diseños: 84 casos, 0 diferencias.
