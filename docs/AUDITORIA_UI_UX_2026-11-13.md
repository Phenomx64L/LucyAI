# Auditoría de la interfaz de Lucy — UI y UX

**13 de noviembre de 2026 · sobre el shell nativo (`lucy-egui`, egui 0.29 + eframe/glow), versión 2.1.1 más lo comprometido hasta `1cee28d`.**

La pregunta que contesta: por qué Lucy *se siente vieja* al lado de Claude, Cursor, Codex y Antigravity, y qué hay que hacer para que deje de sentirse así.

---

## El veredicto, en un párrafo

Lucy no se ve vieja por falta de acabado. Ya recibió tres pasadas de acabado y la sensación no cambió. Se ve vieja por dos decisiones que están por debajo del acabado. **La primera es de paradigma:** Lucy está construida como una consola de administración con ocho módulos, y el agente es uno de ellos; las cuatro herramientas con las que se la compara están construidas al revés: su lateral lista conversaciones, no módulos, y todo lo demás aparece cuando el trabajo lo pide. **La segunda es de lenguaje visual:** texto de 10 a 12 píxeles en un solo peso, rótulos en versalitas, un borde de un píxel alrededor de cada tarjeta, monoespaciada para los datos y un fondo azul-negro. Esa combinación es la firma de los paneles de operaciones de 2018-2021. Las herramientas de agente de hoy se leen como un documento: una columna, tipografía de 14 a 16 píxeles con dos o tres pesos, superficies separadas por tono, y una caja para escribir que lleva dentro el modelo y los permisos.

Las dos cosas tienen arreglo dentro de egui, y casi todo el trabajo está del lado de la disposición y de los tokens, no del lado de reescribir.

## Cómo se hizo, y qué garantía tiene cada parte

- **Capturas reales** de las ocho pantallas y del estado vacío, tomadas con el binario compilado del árbol actual, a 2560×1528 físicos (escala del 150 %, o sea 1707×1019 píxeles lógicos). Las cifras en píxeles de este documento son lógicas salvo que se diga otra cosa.
- **Recuentos sobre el código**, hechos dos veces: primero sobre los ficheros enteros y después solo sobre el código de producción, quitando los módulos de prueba y los comentarios con la misma regla que usan las guardias de la casa. Las cifras que se dan son las segundas.
- **Las referencias, investigadas en la web.** Cuatro agentes, uno por producto, leyeron documentación oficial y notas de versión de 2025-2026 (41 fuentes en total, listadas al final) y marcaron cada patrón como *verificado en una fuente* o *de memoria*. Leyeron texto, no las aplicaciones en marcha.
- **Lo que no llegó a hacerse.** Estaban previstos un crítico que intentara tumbar los hallazgos contra el código y un informe independiente de viabilidad en egui; la sesión se cortó antes de que terminaran. La verificación de las cifras y de las afirmaciones sobre el código la hice yo, y la sección de viabilidad es de conocimiento de egui 0.29 más lo leído en el repositorio, no de una comprobación aparte.
- **Sin usuarios.** Todo lo que aquí se llama «confunde» es una inferencia a partir de lo que se ve y de cómo lo resuelven los productos de referencia, no una observación de alguien usándolo.

## Lo que está bien y no hay que tocar

- **La disciplina del tema.** Todo color sale de `theme.rs`. Cambiar la paleta y la escala es tocar un fichero, no trescientos sitios.
- **Los comandos ejecutados ya van dentro del hilo**, plegados en una línea (`exec_row`). Es el patrón que usan las cuatro referencias.
- **Los atajos del estado vacío salen del estado real del equipo** («Servicios caídos», «Disco C:\ ocupado»), no de categorías genéricas. Tres de los cuatro investigadores señalaron esto como lo que Lucy *no* debe copiar de las referencias: ya lo hace mejor.
- **El comando propuesto se enseña entero.** Las referencias pliegan o resumen la llamada a la herramienta; en administración el PowerShell literal tiene que leerse completo antes de aprobar.
- **La barra de título es propia.** Adelgazar el cromo no depende de Windows.
- **Los iconos**: un solo trazo, un solo tamaño, coherentes.
- **NexShell y el visor de logs son densos y deben serlo.**
- **Cinco idiomas, markdown en el chat, pruebas de contraste y un arnés que mide.**
- **El coste en reposo**: cualquier vista que no sea el tablero gasta 0,0 % de un núcleo.

---

## Hallazgos

Severidad: **crítica** = explica por sí sola buena parte de la queja · **alta** · **media** · **baja**.

### A. El paradigma

**A1 · crítica · Lucy se presenta como ocho módulos, y el agente es el segundo de la lista.**
El carril izquierdo tiene ocho destinos del mismo rango: Dashboard, Terminal IA, NexShell, Visor de logs, Inventario, Compliance, Memoria, Configuración. La conversación —que es el producto— se llama «Terminal IA» y ocupa un hueco entre siete pantallas de datos. En las otras siete, Lucy queda en un carril de unos 250 píxeles a la derecha que repite el hilo entero con líneas de veintiocho caracteres.
*Verificado en las cuatro referencias:* el lateral izquierdo lista conversaciones o sesiones, con «nueva» arriba; ninguna tiene un carril de módulos.

**A2 · alta · La conversación ocupa el 54 % de la ventana.**
Medido sobre la captura de Terminal IA: cuatro bandas de cromo antes del primer mensaje (barra de título, título del módulo, pestañas, y la fila de «CONVERSACIÓN» con los selectores): **178 píxeles**. Debajo, el compositor y la barra de estado: 88. A los lados, el carril de navegación (95) y el panel de trabajo (373), que en reposo enseña «Sin plan todavía». Queda para leer y escribir el 72 % del ancho por el 74 % del alto.

**A3 · alta · Las conversaciones son pestañas, y cerrar una la quita.**
Cada conversación es una pestaña con el principio de la primera orden como título. Cerrarla es `self.tabs.remove(i)` (`main.rs:10050`): no hay una lista donde volver a encontrarla, ni búsqueda. *Verificado:* las cuatro referencias tienen historial lateral con fijar, renombrar y archivar, y búsqueda de conversaciones pasadas (Ctrl+K en Antigravity, Codex y Cursor). Para una herramienta que ejecuta comandos, además, la conversación es rastro de auditoría.

**A4 · alta · Configuración es seis de cada diez textos de la aplicación.**
Medido: 198 de las 323 formas de texto que pintan las ocho pantallas. Nueve paneles, dos columnas, un solo scroll.

**A5 · media · El mismo dato vive en tres y cuatro sitios.**
El estado del equipo se dice en la barra de título («Saludable»/«Atención»), en cuatro píldoras de la cabecera del tablero, en la franja de avisos, en el contador «21 sin leer» de la barra de estado, y además en notificaciones de Windows. El historial de lo ejecutado está en el Visor de logs, en «Auditoría y eventos» del tablero, en la pestaña Ejecución y en la pestaña Trace. El modelo se elige arriba a la derecha del chat y se *lee* en Configuración.

**A6 · media · Los nombres son de dentro.**
Hay dos «terminales» y ninguno es lo que su nombre dice a un recién llegado: «Terminal IA» es el chat y «NexShell» es el terminal. Memoria tiene siete pestañas con vocabulario interno: Núcleo, Cristales, Patrones, Principios. En pantalla se leen «PTY», «Trace» y «Prompt».

### B. La conversación

**B1 · crítica · No hay columna de lectura.**
El ancho de un mensaje de Lucy es `full - 34` (`main.rs:10638`) y el de la burbuja del operador es el 76 % del ancho disponible (`main.rs:10548`): los dos crecen con la ventana. En esta ventana eso son líneas de hasta 1.170 píxeles —unos 190 caracteres a 13 px, cuando lo cómodo son 65 a 80— y un salto de más de mil píxeles entre lo que escribió el operador, pegado a la derecha, y la respuesta, pegada a la izquierda. *Verificado:* Antigravity limita el ancho de la conversación (su opción «ancha» son 960 px). En las otras tres la columna centrada de 720-800 px es de memoria, no de una fuente.

**B2 · crítica · La caja de escribir es lo menos importante de la pantalla.**
Es una píldora de una línea pegada al borde inferior, con tres iconos sin rótulo y la ayuda de teclado metida en el propio texto de relleno. El selector de modelo y el de carpeta están arriba a la derecha, a setecientos píxeles de donde se escribe. En el estado vacío, el saludo y los cuatro atajos están en el tercio de arriba y la caja en el fondo, con quinientos píxeles de nada en medio.
*Verificado en las cuatro:* la caja es una tarjeta de varias líneas que lleva dentro —o pegados a ella— el modelo, el modo de permisos y los adjuntos. En Claude el menú de modelo va junto al botón de enviar; en Codex hay una fila de selectores justo debajo; en Antigravity y Cursor, dentro. Las sugerencias van pegadas a la caja, no a quinientos píxeles.
*No verificado:* que la caja vaya centrada en vacío. Antigravity la fija abajo; para las otras tres es recuerdo. Centrarla es una decisión de este plan, no un hecho de las referencias.

**B3 · alta · La aprobación vive en un panel aparte, y lo que queda en el hilo es un resguardo.**
En la captura se lee, dentro de una respuesta: «1 comando propuesto — ya no está en el panel; pídeselo otra vez». **La frase es honesta y la decisión de fondo está razonada** (`main.rs:4622`): el plan no se guarda entre sesiones porque un paso lleva dentro su visto bueno, y devolver al arranque siguiente una aprobación dada antes de un cierre es lo que no se debe hacer. Lo que envejece no es eso; es que el comando y sus botones vivan a la derecha, lejos del texto que los explica.
*Verificado:* en Antigravity las peticiones de permiso se anclan justo encima de la caja de escribir; en Claude y Cursor salen como tarjeta en el hilo con la ruta completa, el motivo y los botones. En ninguna hay que ir a otro panel para aprobar.

**B4 · media · Una respuesta vacía se pinta como una respuesta.**
Al final del hilo capturado hay un «Lucy 20:23» sin cuerpo, con sus iconos de copiar y reintentar.

**B5 · media · El panel de trabajo está siempre abierto, y dos de sus cinco pestañas son de depuración.**
Plan, Ejecución, Trace, Artefactos y Prompt, a 373 píxeles, abiertos desde el primer segundo. *Verificado:* en Antigravity las secciones vacías del panel no se pintan; en Claude y Cursor, cuánto detalle del trabajo del agente se ve es un ajuste de densidad con tres niveles (una tecla en Claude), no dos pestañas fijas.

**B6 · baja · Cada mensaje lleva su propio cromo.**
Avatar, nombre y hora en monoespaciada en todos los mensajes, y debajo dos iconos de acción de unos 16 píxeles. *Verificado en Antigravity:* los mensajes propios son burbujas a la derecha y lo del agente va sin burbuja.

### C. El sistema visual

**C1 · crítica · Casi todo el texto es de 10 a 12 píxeles, y hay un solo peso.**
Contado en el código de producción: de 302 tamaños de texto puestos a mano, **280 son de 12 px o menos** — el de 11 se usa 171 veces, el de 12, 53, el de 10, 46, y el de 10,5, 10. El cuerpo es de 13. Y la única fuente cargada es Segoe UI Regular: `.strong()` se usa catorce veces y en egui solo cambia el color, no el grosor. Toda la jerarquía se hace con tamaño, mayúsculas y gris.
*Verificado:* Antigravity deja elegir 12, 14 o 16 px de interfaz y **no tiene nada por debajo de 12**; Codex compone interfaz y código a 14; Claude, el cuerpo a 16. Las tres trabajan con varios pesos.

**C2 · alta · La firma es la de un panel de instrumentos.**
Rótulos en versalitas con espaciado (16 sitios de llamada más los títulos de los once paneles), un borde de 1 px en cada tarjeta, píldoras para los estados y monoespaciada para los datos (62 usos). Es el lenguaje de los paneles de operaciones de hace cinco años. *Verificado:* Antigravity separa dos niveles de superficie «por tono y radio, no por líneas»; el tema de Codex se deriva entero de tres colores; Claude usa bordes de 1 px casi del tono del fondo y sombras muy suaves.

**C3 · media · Todo está teñido del mismo azul.**
Las cuatro superficies se derivan del color de acento, así que fondo, tarjetas, bordes y píldoras tiran al mismo tono. *Verificado:* Codex usa `#181818` de fondo con un único acento; Claude, grises «siempre cálidos, nunca azulados» con un único acento.

**C4 · media · Demasiadas píldoras.**
La cabecera del tablero tiene seis seguidas. Configuración usa píldoras para contar («1 de 6», «5 datos», «6 detectados»). Cuando todo es una píldora, ninguna señala nada.

**C5 · baja · Lucy tiene tres caras.**
Un retrato ilustrado en el estado vacío, un destello dentro de un cuadrado en el hilo y otro avatar redondo en el carril.

### D. Las pantallas de datos

**D1 · alta · El tablero contesta «cuánta CPU» antes que «qué necesita atención».**
Cuatro tarjetas de porcentaje, las treinta y dos barras de hilos y la tabla de procesos son lo que ya enseña el Administrador de tareas. Lo que solo Lucy sabe —«1 servicio con fallo de arranque»— es la franja más fina de la pantalla.

**D2 · alta · Los estados vacíos parecen averías.**
Inventario sin escanear pinta cinco baldosas con una raya y dos botones «Escanear». Compliance es una pantalla entera para un botón. (La raya en sí es una decisión razonada —«nunca escaneado no es cero»—; lo que falla es que la pantalla entera sea eso.)

**D3 · alta · Memoria enseña la base de datos, no lo que Lucy recuerda.**
Las tarjetas vuelcan markdown sin pintar, tuberías de PowerShell enteras, identificadores («#928»), puntos de importancia y la etiqueta «auto». Hay dos entradas seguidas con el mismo título.

**D4 · media · En las siete pantallas, el carril de Lucy repite el hilo en vez de ayudar con la pantalla.**
En Inventario o en Compliance, lo útil a la derecha sería una caja para preguntar sobre *eso*.

### E. Los flujos

**E1 · alta · Abrir Lucy son dos alarmas.**
En el primer minuto de las capturas Lucy lanzó dos notificaciones de Windows, la barra de título pasó a «Atención» y el contador subió a «21 sin leer».

**E2 · alta · No hay primera vez.**
No existe pantalla de bienvenida. Quien instala Lucy tiene que saber que el modelo se elige arriba a la derecha del chat y que la clave se pega en la pantalla más cargada de la aplicación. *Verificado:* Antigravity abre con una sola pantalla y una pregunta; Codex, con cuatro pasos (instalar, entrar, elegir dónde trabajar, enviar el primer mensaje).

**E3 · alta · No hay teclado.**
En el código de producción no hay un solo atajo global: lo único que mira la tecla Ctrl es pegar. La paleta de mandatos existe, pero solo se abre escribiendo `/` en la caja. *Verificado:* Codex, Antigravity y Cursor tienen paleta con Ctrl+K o Ctrl+Mayús+P; Claude y Codex, además, una hoja con todos los atajos en Ctrl+/; las cuatro, «nueva conversación» en Ctrl+N.

**E4 · media · Los objetivos de clic son pequeños.**
Los iconos bajo cada mensaje y los de la cabecera rondan los 16 píxeles; el mínimo razonable son 24-28.

---

## Qué hacen las referencias

Solo lo que los investigadores vieron en una fuente; lo que era recuerdo está marcado.

| | Claude | Cursor | Codex | Antigravity |
|---|---|---|---|---|
| El lateral izquierdo | sesiones, con «+ New» arriba | todos los agentes, en curso y pasados | «New chat» y recientes | proyectos y conversaciones; fijados |
| La caja de escribir | tarjeta multilínea; adjuntos, carpeta, modo de permiso y modelo dentro | multilínea; modo y modelo dentro; ficheros como píldoras | fila de selectores debajo: dónde, permiso, modelo | modelo, permisos, adjuntos y micrófono dentro |
| En vacío | píldoras de arranque sobre la tarjeta *(centrado: de memoria)* | *(de memoria)* | *(de memoria)* | saludo arriba, caja **abajo**, tres sugerencias |
| El trabajo del agente | una línea-resumen por herramienta; tres densidades con Ctrl+O | densidad en tres niveles; tarjeta de tareas persistente | líneas «Ran…» plegables y «Worked for 6m 40s» | filas plegables de una línea; tres iconos de estado |
| Dónde se aprueba | tarjeta en el hilo: una vez, siempre, denegar | tarjeta con ruta, motivo y «Allow» | en la conversación, con estado y nivel de riesgo | anclado encima de la caja |
| El panel derecho | paneles a demanda: terminal, cambios, ficheros | pestañas; se maximiza | terminal abajo, revisión al lado | pestañas; las secciones vacías no se pintan |
| Paleta y atajos | Ctrl+N, hoja en Ctrl+/ | Ctrl+K busca conversaciones | Ctrl+K, Ctrl+N, Ctrl+B, Ctrl+, | Ctrl+K, Ctrl+P, Ctrl+Mayús+P |
| Cuerpo | 16 px | *(~13, de memoria)* | 14 px | 12 / 14 / 16 a elegir; mínimo 12 |
| Color | neutros cálidos, un acento | *(neutro, de memoria)* | `#181818`, un acento; tema de tres colores | lateral y título comparten fondo; el contenido flota como tarjeta |

**Lo que comparten las cuatro, verificado:** el lateral es la lista de trabajo; la caja lleva los controles; el trabajo del agente se pliega en líneas; los paneles aparecen cuando hay algo; hay teclado; las superficies se separan por tono.

**Lo que los cuatro investigadores dijeron que Lucy no debe copiar**, y coinciden:

- **Plegar o resumir el comando antes de aprobarlo.** Plegar la salida de lo ya ejecutado está bien; el comando pendiente se lee entero.
- **Un modo de «acceso total» a un clic**, o delegar la aprobación en otro modelo. En un editor el daño se queda en un árbol de código; Lucy ejecuta PowerShell, a veces elevado, sobre máquinas reales.
- **Un «Deshacer» genérico.** Un servicio detenido o una cuenta borrada no siempre tienen vuelta.
- **Varios agentes a la vez sobre el mismo equipo.**
- **Disolverlo todo en el chat.** Tablero, inventario y cumplimiento son destinos que un administrador consulta sin conversar; tienen que seguir a un clic y con su densidad.
- **Lo que es de un editor de código**: ramas, revisión de git, árbol de ficheros, navegador integrado.
- **Las marcas**: la paleta crema y terracota, Google Sans, los temas importables.

---

## El plan

### Principios

1. **El agente es la casa, y las herramientas del equipo siguen a un clic.** El lateral lista conversaciones; debajo, las pantallas de datos, que no desaparecen.
2. **Una columna para leer y una caja para escribir**, del mismo ancho, a cualquier tamaño de ventana.
3. **Peso y espacio en vez de bordes y mayúsculas.**
4. **Cada cosa en un solo sitio.**
5. **La aprobación es el producto.** Siempre a la vista, siempre con el comando entero, nunca en otro panel.
6. **Silencio por defecto.** Lucy interrumpe cuando hay que decidir algo, no cuando arranca.
7. **Todo cambio se mide**, antes y después.

### La dirección visual

**Tipografía.** Inter (licencia SIL OFL, se puede empaquetar) en tres pesos: 400, 500 y 600. La alternativa de coste cero es Segoe UI con su Semibold, que ya está en `C:\Windows\Fonts\seguisb.ttf`. La razón para preferir Inter es técnica: egui dibuja el texto sin *hinting*, y Segoe UI está diseñada para apoyarse en él; Inter está pensada para pantalla sin esa ayuda. **Esto hay que comprobarlo con una captura comparada el primer día de la fase 0**, no darlo por hecho. Monoespaciada solo para código y comandos: Cascadia Mono.

| papel | hoy | propuesta |
|---|---|---|
| leyenda | 10 – 11 | 12 (nada por debajo) |
| secundario | 12 | 13 |
| interfaz | 13 | 14 |
| cuerpo del hilo | 13 | **15**, interlínea 1,55 |
| título de panel | 11 en versalitas | 13 en peso 600, minúscula |
| título de pantalla | 18 | 20 en peso 600 |
| saludo | 22 – 30 | 28 en peso 500 |

**Color.** Grises neutros; el acento se queda para la acción principal y el foco.

| | oscuro | claro |
|---|---|---|
| lateral y barra de título | `#0D0E10` | `#EFEFEC` |
| lienzo | `#131416` | `#F7F7F5` |
| superficie | `#1B1C1F` | `#FFFFFF` |
| superficie alzada | `#232529` | `#F0F0ED` |
| filete | blanco al 7 % | negro al 9 % |
| texto | `#ECECEE` | `#1B1C1F` |
| texto secundario | `#A3A6AD` | `#5C5F66` |
| texto terciario | `#80838B` | `#7D8088` |
| acento | el de la paleta elegida (Esmeralda `#34D399`) | `#0B8A60` |

Las cinco paletas de acento se conservan; lo que cambia es que dejan de teñir las superficies. Los valores son un punto de partida: tienen que pasar las pruebas de contraste que ya existen antes de darse por buenos.

**Forma.** Radios de 8 (controles), 12 (tarjetas) y 18 (la caja y los paneles). Borde solo en campos de texto y separadores. Las tarjetas se distinguen por relleno. Sombra suave solo en lo que flota. Rejilla de 4: 4, 8, 12, 16, 24, 32, 48.

**Movimiento.** 120 a 180 ms, solo para lo que aparece o se pliega. Nada ambiental.

### La pantalla principal, región por región

- **Barra de título, 36 px**, del mismo fondo que el lateral. Botón de plegar el lateral, el título de la conversación en el centro, los controles de ventana.
- **Lateral, 248 px, plegable (Ctrl+B).** Arriba: «Nueva conversación» (Ctrl+N) y «Buscar» (Ctrl+K). En medio: las conversaciones, por fecha, cada una con su estado —trabajando, o esperando una aprobación—. Debajo, bajo el rótulo «Este equipo»: Tablero, Terminal, Registro, Inventario, Cumplimiento, Memoria. Al pie: el nombre del equipo con un punto de estado, los avisos sin leer y Ajustes (Ctrl+,).
- **El hilo.** Una columna centrada de 760 px como máximo. Lucy escribe sin burbuja; el operador, en una burbuja suave alineada a la derecha *dentro de la misma columna*. Lo ya ejecutado son filas de una línea, como hoy.
- **La aprobación.** Mientras un comando espera permiso, su tarjeta va **anclada encima de la caja**: el PowerShell entero, lo que opina el guardarraíl, y Ejecutar / Editar / Rechazar con Intro y Esc. No se puede perder desplazando el hilo. Resuelta, pasa al hilo como una fila más. Tras un reinicio, un comando que quedó sin aprobar se enseña como «propuesto, no ejecutado» con un botón para volver a proponerlo: ninguna aprobación se guarda.
- **La caja.** Del ancho de la columna, tres líneas de alto desde el principio. Dentro, abajo: adjuntar, modelo, modo de permisos, carpeta; a la derecha, el gasto, micrófono y enviar. En vacío va centrada bajo el saludo, con los atajos debajo.
- **El panel derecho.** Cerrado. Se abre —redimensionable, de 420 a 560 px— cuando hay un plan o un resultado, o cuando el operador abre una herramienta del equipo junto a la conversación. Las secciones vacías no se pintan. «Trace» y «Prompt» dejan de ser pestañas: pasan a un nivel de detalle que se elige con una tecla.
- **Sin barra de estado.** El gasto y el modelo van en la caja; los avisos, al pie del lateral.

### Fases

Cada una deja la aplicación usable y mejor que antes.

| fase | qué entrega | días | cómo se mide |
|---|---|---|---|
| **0 · Cimientos** | la fuente con sus pesos (tras la captura comparada); la escala nueva; la paleta neutra; rótulos en minúscula; tarjetas por relleno | 3 – 4 | textos de 12 px o menos: de 280 a menos de 60 · textos por debajo de 12: de 227 a 0 · pesos: de 1 a 3 · contraste y desbordamiento en verde |
| **1 · La conversación** | columna de lectura; mensajes sin cromo repetido; la caja nueva con modelo y modo dentro; el vacío centrado; la aprobación anclada sobre la caja; el turno sin respuesta dice qué pasó | 6 – 8 | línea máxima: de ~190 a 80 caracteres · salto del ojo: de más de 1.000 px a 760 · sitios donde hay que mirar para aprobar: de 2 a 1 |
| **2 · El armazón** | lateral con historial, búsqueda y herramientas; barra de título de 36 px; fuera la barra de estado; panel derecho a demanda; Ctrl+K, Ctrl+N, Ctrl+B, Ctrl+, y la hoja de atajos | 6 – 8 | bandas de cromo sobre el primer mensaje: de 4 a 1 · área de conversación: del 54 % a más del 70 % · atajos globales: de 0 a 8 · conversaciones recuperables tras cerrarlas: de ninguna a todas |
| **3 · Las pantallas** | tablero que abre por lo que necesita atención; Inventario y Cumplimiento sin pantalla vacía; Memoria pintada y simplificada; Ajustes en pestañas; cada herramienta se puede abrir junto a la conversación | 8 – 12 | formas de texto por pantalla (Ajustes: de 198 a menos de 90 en la primera) · pantallas vacías sin acción: 0 |
| **4 · Primera vez y silencio** | bienvenida de una pantalla (modelo y clave, u Ollama detectado); resumen al abrir en vez de notificaciones; objetivos de 28 px; foco visible | 3 – 5 | notificaciones en el primer minuto: de 2 a 0 · pasos hasta la primera orden |

Total: de 26 a 37 días de trabajo. Es una estimación sin contrastar: el informe de viabilidad que debía revisarla no llegó a terminar. Las fases 0 y 1 solas ya cambian lo que se ve al abrir.

La fase 2 es la que tiene trabajo debajo de la cara: hoy las conversaciones se guardan como pestañas dentro de `app.ron`, y un historial que sobreviva a cerrarlas necesita su propio almacén.

### Lo que egui permite

De conocimiento de egui 0.29 y de lo leído en el repositorio; sin comprobación independiente.

| qué | ¿se puede? | con qué |
|---|---|---|
| varios pesos de fuente | sí | cada peso se registra como una familia con nombre; egui no lee fuentes variables, así que son ficheros estáticos (unos 300 KB por peso) |
| columna centrada con ancho máximo | sí | es disposición |
| caja multilínea con controles dentro | sí | la caja ya es `TextEdit::multiline`; los controles se pintan en el mismo marco |
| tarjeta anclada sobre la caja, plegado animado | sí | `animate_bool`, que ya se usa para la entrada de los mensajes |
| resaltado de código | con trabajo | `egui_commonmark` lo trae como característica opcional (arrastra `syntect`, que engorda el binario) |
| superficies sin borde, radios, sombras suaves | sí | `epaint` tiene sombra con desenfoque |
| desenfoque de fondo, Mica | no | medido: el backend de OpenGL no entrega alfa por píxel en Windows |
| paleta Ctrl+K y atajos globales | sí | `consume_shortcut`; la lista de mandatos ya existe |
| lateral y panel plegables y redimensionables | sí | `SidePanel` |
| listas largas | sí | `ScrollArea::show_rows` |
| historial de conversaciones | con trabajo | hace falta un almacén; no es un problema de egui |

### Lo que tienes que decidir tú

1. **¿El agente es la casa?** El carril de ocho módulos se convierte en un lateral con el historial arriba y las herramientas del equipo debajo. Es la decisión de la que cuelga todo lo demás. *Recomiendo que sí.*
2. **Los nombres.** «Terminal IA» pasaría a ser simplemente Lucy; «NexShell», Terminal; «Visor de logs», Registro; «Compliance», Cumplimiento. *Recomiendo cambiarlos, y conservar «NexShell» solo si lo quieres como marca.*
3. **La fuente.** Inter empaquetada (tres pesos, igual en todos los equipos, unos 900 KB) o Segoe UI con su Semibold (dos pesos, cero bytes). *Recomiendo Inter, y que lo decida la captura comparada.*
4. **El color.** Grises neutros con acento contenido, o conservar el azul-negro teñido y el «cristal». *Recomiendo neutros; «Profundidad del fondo» puede seguir existiendo, apagada de serie.*
5. **El retrato de Lucy.** Una sola identidad, en el vacío y en el lateral: el retrato o una marca abstracta. *Es marca, no usabilidad: tu criterio.*
6. **El alcance.** Las cinco fases, o las fases 0 a 2 y se vuelve a mirar. *Recomiendo comprometerse con 0-2 y decidir 3-4 con la aplicación nueva delante.*

### Lo que no hay que hacer

- **Una cuarta pasada de acabado** sobre la disposición actual.
- **Perseguir Mica o acrílico.**
- **Cambiar de toolkit ahora.** El problema no es egui.
- **Copiar lo que es de un editor de código**, ni los modos de acceso total, ni el «Deshacer» genérico (ver arriba).
- **Quitarle densidad al terminal y al registro.**
- **Añadir más paletas, más cristal o más animación.**

### El techo

Lo que egui no va a igualar: el texto no lleva suavizado de subpíxel ni *hinting*, así que a igual tamaño se ve algo más blando que en una aplicación web (a 15 px y con escala del 150 % la diferencia se reduce); no hay desenfoque de lo que queda detrás de un panel; y seleccionar texto a lo largo de varios bloques de un mensaje es más torpe. Nada de eso es lo que hoy hace que Lucy se vea vieja.

---

## Anexo 1 — las medidas

Todas sobre código de producción (sin módulos de prueba ni comentarios), salvo las de captura.

| medida | valor | de dónde sale |
|---|---|---|
| formas de texto, las ocho pantallas enteras | 323 | `cuanto_hay_de_verdad_en_configuracion` |
| de ellas, en Configuración | 198 (61 %) | ídem |
| tamaños de texto puestos a mano | 302 | recuento de `theme::FS_*` |
| de ellos, de 12 px o menos | 280 | ídem |
| de ellos, por debajo de 12 px | 227 | ídem: 46 de 10 px, 10 de 10,5 y 171 de 11 |
| pesos de fuente cargados | 1 | `theme.rs:1336` |
| rótulos en versalitas | 16 sitios, más los títulos de 11 paneles | `instrument_label(`, `panel(` |
| usos de monoespaciada | 62 | `.monospace()` |
| atajos de teclado globales | 0 | lo único con Ctrl es pegar (`main.rs:2996`) |
| ancho máximo de un mensaje de Lucy | el de la ventana menos 34 px | `main.rs:10638` |
| ancho de la burbuja del operador | 76 % del disponible | `main.rs:10548` |
| cromo sobre el primer mensaje | 178 px, cuatro bandas | captura del estado vacío |
| área de la ventana para la conversación | 54 % | ídem |
| notificaciones de Windows en el primer minuto | 2 | capturas del tablero y de Configuración |

## Anexo 2 — las fuentes de las referencias

Consultadas el 13 de noviembre de 2026. Se leyó texto, no las aplicaciones.

**Claude** — code.claude.com/docs/en/desktop.md · claude.com/blog/claude-code-desktop-redesign · support.claude.com (artefactos; notas de versión; modelo y esfuerzo) · aiuxplayground.com/teardowns/claude/composer · kindatechnical.com (recorrido de la interfaz web) · design.hagicode.com/designs/claude

**Cursor** — cursor.com/changelog y sus entradas 2.0, 3.0, 3.1 y 3.4 · cursor.com/blog/cursor-3 · cursor.com/docs/agent (overview, modes, terminal, run-modes, agents-window) · forum.cursor.com (hilo 160526) · designcompass.org (el sistema de iconos) · developertoolkit.ai (Agents Window)

**Codex** — learn.chatgpt.com/docs: app, windows/windows-app, reference/commands, reference/settings, permission-modes, agent-approvals-security, reference/slash-commands, cli, ide, cloud, changelog · learn.chatgpt.com/codex/code-review

**Antigravity** — antigravity.google/blog/introducing-google-antigravity-2 · antigravity.google/changelog.md · antigravity.google/docs: getting-started, permissions, side-panel, search, features
