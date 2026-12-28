---
id: own-lessons
title: Escribir una lección propia
group: reference
keywords: lección propia, mi lección, escribir una lección, enseñar, formación, taller, personas nuevas, curso, emblesson, compartir una lección, importar una lección
---
# Escribir una lección propia

Un taller puede escribir lecciones para su gente: cómo hacen su insignia
para gorras o cómo preparan un pedido. Una lección es un archivo de texto
que termina en `.emblesson`. Funciona como las lecciones del programa:
muestra un paso cada vez, marca dónde hacer clic y comprueba el diseño.

## Añadir y compartir lecciones

- Para añadir una lección, use **Mis recursos** y después **Importar** en
  **Lecciones**. Aparece entonces en [Todos los tutoriales](tutorials),
  debajo de «Lecciones propias».
- **Exportar** escribe allí todas sus lecciones en un archivo zip para los
  otros ordenadores del taller.

## Un ejemplo

Escriba este texto con un editor de texto (por ejemplo el Bloc de notas) y
guárdelo como `gold-dot.emblesson`. (En el Bloc de notas, elija antes **Todos
los archivos** en **Tipo**: así el nombre no recibe `.txt` al final.)

```
title = "A gold dot with a border"
minutes = 5
text = """
Our first badge, for new people in the shop.

## Draw the dot

1. Click **Ellipse**.
2. Drag from corner to corner. Hold Ctrl to get a circle.

## Add the border

1. Click the dot with the **Select** tool.
2. Click **Border**. The window shows the settings of the border.
"""

[[step]]
item = ["Draw the dot", 1]
open = "first-steps"

[[step]]
command = "Digitize > Basic Shapes > Ellipse"

[[step]]
item = ["Draw the dot", 2]
drag = [[-30.0, -30.0], [30.0, 30.0]]
holding = ["ctrl"]
expect = { objects = 1 }

[[step]]
item = ["Add the border", 1]
command = "Digitize > Select > Select"

[[step]]
click = [0.0, 0.0]
expect = { selected = 1 }

[[step]]
item = ["Add the border", 2]
command = "Digitize > Decorate > Border"
expect = { window = "Border" }
```

## Las partes de una lección

- `text` es lo que lee el usuario. Cada línea con `##` empieza una sección,
  y los elementos numerados son los pasos. Dos asteriscos a cada lado ponen
  una palabra en negrita.
- `[[step]]` es una cosa que hace el usuario. `item` dice a qué elemento
  numerado pertenece: la sección y el número.
- Los nombres de pestañas, comandos, botones y ventanas son los nombres en
  inglés. La lección los encuentra en cada idioma del programa.
- Los puntos del lienzo están en mm desde el centro: hacia la derecha y
  hacia abajo.
- `expect` es la comprobación: la lección sigue cuando el diseño está así.

| Paso | Lo que hace el usuario |
|---|---|
| `open` | Abre un diseño inicial del programa. |
| `command` | Hace clic en un comando: «Tab > Panel > Command». |
| `click`, `clicks`, `drag` | Hace clic o arrastra en el lienzo. |
| `thread` | Hace clic en un hilo del diseño. |
| `button`, `field`, `type`, `set`, `choose` | Trabaja en una ventana: un botón, un campo, un texto, un valor, una lista. |
| `key`, `close` | Pulsa Intro, Esc, Supr o Tab, o cierra una ventana. |

Las comprobaciones de `expect` son `objects`, `selected`, `kinds`, `threads`,
`colors`, `holes`, `window`, `on`, `fabric` y `shows`.

## Lo que una lección no puede hacer

Una lección puede venir de otra persona, así que puede hacer poco: marca y
comprueba, y usted hace cada paso. No puede escribir archivos, enviar,
iniciar scripts ni cambiar sus opciones, y no tiene **Hacerlo por mí**. Si
un archivo no es correcto, la importación dice el paso y el motivo.
