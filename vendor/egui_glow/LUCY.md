# egui_glow 0.29.1, con un parche de Lucy

Copia de [egui_glow 0.29.1](https://github.com/emilk/egui/tree/0.29.1/crates/egui_glow),
de Emil Ernerfeldt y colaboradores, bajo licencia **MIT o Apache-2.0** a elección
(ver `Cargo.toml`; el texto MIT, en `LICENSE-MIT`). El workspace la usa en lugar
de la de crates.io con `[patch.crates-io]`.

## Por qué

egui 0.29.1 sube el atlas de letras a la tarjeta gráfica con `coverage.powf(0.55)`.
El propio egui dice de ese 0,55 que es «una constante mágica elegida a ojo»
(`epaint/src/image.rs`). Ese refuerzo engorda los bordes de cada letra. Sobre fondo
oscuro compensa que el texto claro se vea flaco. Sobre fondo claro ennegrece y
emborrona el texto oscuro: era lo que se veía mal en el tema claro de Lucy
(22-nov-2026). Con la misma tinta medida, el texto se veía más pesado en claro que
en oscuro. Las versiones posteriores de egui lo resolvieron con un ajuste por tema.

## Qué cambia

Solo `src/painter.rs` y una línea de `src/lib.rs`. Cada sitio lleva
«PARCHE DE LUCY» en un comentario.

- `pon_gamma_del_texto(Option<f32>)` elige el refuerzo. `None` es el de serie.
- El `Painter` guarda en memoria una copia del atlas, en cobertura. La copia se
  mantiene al día con los trozos que egui va mandando. Así, cuando el refuerzo
  cambia, se vuelve a subir el atlas entero sin que egui tenga que reconstruirlo.
- Tres pruebas: `pruebas_de_lucy`, al final de `painter.rs`.
- Fuera el ejemplo `pure_glow` y sus dependencias de desarrollo (glutin): Cargo
  no deja probar un paquete de fuera del workspace que las pida, y Lucy no usa el
  ejemplo. Las pruebas se corren con `cargo test -p egui_glow --lib`.

## Cuándo quitarla

Cuando Lucy pase a una egui que tenga su propio ajuste por tema
(`text_alpha_from_coverage`). Entonces se borra este directorio y el
`[patch.crates-io]` del workspace.
