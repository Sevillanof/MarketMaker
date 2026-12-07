# Grabaciones: micro-interacciones (PR #262, segunda tanda)

Build de desarrollo local, Chromium, 1280×800, datos de prueba. `antes/` es el commit 156e61a; `despues/`, 6efeb63. Mismo nombre en las dos carpetas.

| Video | Qué se hace | Cuadros antes → después |
|---|---|---|
| hover-y-foco | Mouse sobre botón y menú; recorrido con Tab | 97 → 65 |
| menu-cuenta | Menú de cuenta, cambio de tienda, campana | 21 → 48 |
| productos-filtros-paginas | Filtros, elegir producto, nuevo producto | 65 → 121 |
| toggles-y-campos | Interruptor, foco en campo, ayuda | 42 → 59 |
| campo-error-y-aviso | Crear cupón vacío (error) y completo | 29 → 39 |
| datos-guardar | Guardado automático y ventana de borrar | 46 → 46 |
| carrito-filas | Agregar dos, sumar uno, quitar fila | 99 → 112 |
| tienda-hover-faq-paginado | Tarjeta, paginación, pregunta frecuente | 35 → 47 |
| editor-bloques | Elegir bloque, menú ⋯, ajustes avanzados | 35 → 61 |
| editor-paneles-y-tema | Paneles, temas, secciones, celular/compu | 221 → 229 |

Cuadros = cuadros distintos que pintó el navegador (más suele ser más fluido, no es una medida de calidad por sí sola).

- Cuadros en blanco (≥97 % de un color): 0 en todos, antes y después.
- Tirones (cuadros de más de 50 ms): 0, salvo editor-paneles-y-tema (1 antes y 1 después, peor 75 y 78 ms).
