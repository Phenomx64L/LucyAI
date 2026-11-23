# egui_commonmark_backend 0.18.0, con un parche de Lucy

Copia de [egui_commonmark_backend 0.18.0](https://github.com/lampsitter/egui_commonmark),
bajo licencia **MIT o Apache-2.0** a elección (`LICENSE-MIT`, `LICENSE-APACHE`). El
workspace la usa en lugar de la de crates.io con `[patch.crates-io]`.

## Por qué

En egui 0.29, `RichText::strong()` cambia el color, no el grosor. El visor de
Markdown marca así la negrita y los títulos, de modo que en las respuestas de Lucy
la negrita no pesaba más que el texto de al lado. Era el hallazgo C1 de la
auditoría UI/UX, y quedó pendiente de la fase 1 (verificación del plan, 22-nov-2026).

## Qué cambia

Solo `Style::to_richtext` en `src/misc.rs`, marcado con «PARCHE DE LUCY». Si el
estilo del `Ui` define un `TextStyle::Name("strong")`, su familia pinta la negrita
y los títulos de nivel 0 a 3. Si no lo define, el comportamiento es el de upstream.
Lucy lo define solo en el hilo (`theme::estilo_del_hilo`).

Y dos literales `0.6` y `3.0` de `src/elements.rs` llevan ahora su `_f32`. Desde
crates.io sus avisos salían silenciados; desde `vendor/` se ven, y rustc anuncia
que serán error.

## Cuándo quitarla

Cuando egui_commonmark permita elegir la fuente de la negrita, o Lucy pase a una
egui donde `strong()` tenga grosor. Entonces se borra este directorio y su línea de
`[patch.crates-io]`.
