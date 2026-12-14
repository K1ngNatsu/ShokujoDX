---
id: lettering-from-shapes
title: Letras desde formas
group: design
keywords: logotipo, texto del logotipo, contornos de texto, contornos, formas, texto vectorial, letras, sin fuente, convertir texto, letras de satén, letras desde formas
---
# Letras desde formas

El texto de un logotipo es a menudo formas sin fuente: contornos en un
archivo SVG, PDF o EPS. **Letras > Letras desde formas** hace letras con
estas formas. El motor de letras borda cada forma como borda una letra de
una fuente: divide la letra en trazos, hace columnas de satén a lo largo
de los trazos y busca un orden de bordado con pocos cortes.

## Hacer letras desde formas

1. Importe el logotipo (**Archivo > Importar arte**) o dibuje las letras
   como rellenos.
2. Seleccione los rellenos, las columnas de satén o las formas
   vectoriales del texto. No seleccione las otras partes del logotipo.
3. Haga clic en **Letras > Letras desde formas** (también en **Arte >
   Convertir**). Una ventana pequeña muestra el progreso. Haga clic en **Parada** para dejar las formas
   como están.
4. Las formas se convierten en objetos de letras. Cada objeto de letras
   se borda en el lugar de la primera de sus formas, con el hilo de las
   formas.

**Deshacer** devuelve las formas.

## Cómo encuentra el programa las letras

- Cada forma separada es una letra. Una forma pequeña sobre o bajo una
  letra (el punto de una «i», un acento) es una parte de esa letra. Una
  forma en un agujero de una letra (el punto en un cero) también es una
  parte de esa letra.
- Las letras con trazos de un ancho parecido son un objeto de letras. El
  texto de otro tamaño (una línea de texto pequeño bajo un nombre grande)
  se convierte en un segundo objeto de letras.
- Las formas de hilos o colores diferentes se convierten en objetos de
  letras diferentes.
- Las columnas de satén de un hilo son juntas un área, así que las
  columnas que **A satén** o **Imagen a diseño** hicieron de una letra son
  una letra. Las puntadas rectas seleccionadas en esa área (los
  desplazamientos entre las columnas) van con ellas.
- Una forma sin área (una línea) no es una letra. Se queda como está.
- La altura de las letras es la altura de sus mayúsculas (o de sus letras
  altas) sobre la línea base. La línea base es la línea sobre la que
  están las letras: los rasgos descendentes de g, p e y van debajo de
  ella, también en una palabra en la que la mayoría de las letras los
  tiene. Una coma debajo de la línea es una letra de la línea.
- Las líneas se cosen una después de otra, desde arriba. Cada línea
  después de la primera se cose desde su extremo más cercano al final de
  la línea anterior. Así, una línea bajo una línea que termina a la
  derecha se cose de derecha a izquierda, y la aguja no vuelve a cruzar
  el logotipo.

## Cambiar las letras

Las letras desde formas tienen los ajustes de todas las letras: la
altura, el tipo de puntada (**Automático**, **Satén** o **Relleno**), la
base, la compensación de tiro, **Negrita** y **Cursiva**, la envolvente,
las esquinas en inglete y el recorte. Puede mover, girar y escalar letras
sueltas. Las letras se quedan en su lugar en el logotipo.

No tienen texto ni fuente, así que no puede escribir en ellas ni cambiar
su fuente. La lista de objetos muestra «Letras desde formas».

## Hacer las letras de nuevo

Un diseño conserva las letras de la versión del programa que las hizo,
así que borda igual después de una actualización. Una versión más nueva
puede hacer mejores letras (por ejemplo, menos cortes entre las letras).
Para obtenerlas, seleccione las letras y haga clic en **Letras > Hacer
las letras de nuevo** (también en el menú contextual del objeto).

- Las letras se quedan en su lugar, con sus ajustes y los cambios de
  letras sueltas.
- Una ventana pequeña muestra el progreso. Haga clic en **Parada** para
  dejar las letras como están.
- Si ninguna letra cambia y las líneas se cosen en el mismo orden, el
  diseño no cambia.

**Deshacer** devuelve las letras de antes.

## Texto japonés

El programa no sabe qué caracteres son las formas. Si el texto es
japonés (kana y kanji), seleccione las letras y marque **Texto japonés**
en Propiedades del objeto. El programa hace las letras de nuevo con los
pasos de las letras japonesas: los extremos de los trazos se quedan
dentro de las formas. Desmárquelo para volver a los pasos de las letras
latinas. **Hacer las letras de nuevo** conserva la elección.

## Consejos

- En **Automático**, los trazos muy estrechos se bordan como pespuntes y
  los trazos muy anchos como tatami, como en las letras de una fuente.
  Una letra que las columnas no cubren bien se borda como relleno. Use
  **Satén** para bordar todas las letras como columnas de satén.
- Si una letra no se ve bien, dele su propio tipo de puntada: seleccione
  las letras, use la herramienta **Remodelar**, haga clic en el rombo de
  la letra y ajuste **Tipo de puntada** en Propiedades del objeto.
- El texto que en el archivo todavía es texto (no contornos) no se
  importa. Convierta primero el texto en contornos (trazados) en su
  programa de dibujo.
