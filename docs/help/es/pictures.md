---
id: pictures
title: Imágenes e Imagen a diseño
group: design
keywords: imagen, gráfico, foto, png, jpeg, bmp, tiff, gif, imagen de fondo, recortar, ajustar, brillo, contraste, enfocar, preparar colores, calcar, clic para bordar, imagen a diseño, asistente, digitalización automática, fondo, recortar motivo, quitar fondo, simplificar, detalle, motas, igualar, colores, carta de hilos, puntadas, automático, satén, relleno, contorno, dibujo de líneas, puntada fotográfica, punto de cruz, comprobaciones, terminar
---
# Imágenes e Imagen a diseño

Una imagen puede pasar a ser bordado de tres formas:

- **Imagen a diseño**: un asistente crea los objetos por usted, paso a
  paso.
- **Calcar** y **Clic para bordar**: el programa crea formas vectoriales u
  objetos a partir de las áreas de color de una imagen de fondo.
- **A mano**: usted dibuja los objetos sobre la imagen de fondo con las
  herramientas de Digitalizar.

Un logotipo o un dibujo con pocos colores planos da el mejor resultado.

## La imagen de fondo

**Archivo > Cargar imagen de fondo** pone una imagen PNG, JPEG, BMP, TIFF
o GIF atenuada bajo el diseño, para que pueda dibujar sobre ella. Una foto
de un teléfono llega derecha, y sin el lugar, la hora y la cámara que el
teléfono escribió en ella: el archivo del diseño no los pasa a un cliente. La
imagen está bloqueada, así un clic sobre ella no la mueve.

La parte **Imagen de fondo** de Propiedades del objeto (haga clic en un
lugar vacío del lienzo) tiene:

- **Mostrar**, **Bloquear** y la atenuación de la imagen.
- **Ancho** (la altura sigue), **Centro X** e **Y**.
- **Reemplazar…** carga otra imagen en lugar de esta.
- **Añadir imagen…** pone una imagen más encima. Una lista muestra todas las
  imágenes, la de arriba primero: haga clic en una imagen para cambiarla y
  use las flechas para subirla o bajarla. Calcar, recortar y las demás
  herramientas de imagen trabajan con la imagen en la que hizo clic.
- **Editar en otro programa** abre la imagen en el programa de imágenes
  del ordenador. Guárdela allí: la imagen de fondo cambia aquí.
- **Quitar**.

También puede copiar una imagen en otro programa (una captura de pantalla,
una imagen de la web) y pulsar **Ctrl+V** en el lienzo, o hacer clic en
**Arte > Imagen > Pegar imagen**. Una imagen nueva sobre otras no está
bloqueada: arrástrela a su lugar y luego bloquéela.

La imagen de fondo no se borda.

![El logotipo de la hoja como imagen de fondo](logo-by-hand-start)

## Herramientas de imagen

**Arte > Herramientas de imagen** tiene:

- **Ajustar imagen**: **Brillo**, **Contraste** y **Enfocar**. Haga clic
  en **Aplicar**.
- **Preparar colores**: menos **Colores**, **Quitar motas menores que**
  (las áreas con menos píxeles toman el color de alrededor) y **Bordes
  limpios**. Así la imagen queda lista para calcar o para digitalizar a
  mano. **Añadir estos hilos** añade un hilo del diseño para cada color.
- **Recortar caja**, **Recortar óvalo** y **Recortar forma** (Arte >
  Imagen) recortan la imagen a una caja, un óvalo o una forma que usted
  marca con clics.

## Calcar y clic para bordar

- **Calcar imagen**: cada área de color de la imagen de fondo pasa a ser
  una forma vectorial de su color (no el fondo). **Suavizado** define
  cuánto pueden alejarse las curvas de los bordes de los píxeles;
  **Esquinas** define qué giros quedan agudos; **Omitir zonas bajo** salta
  las áreas pequeñas. El suavizado conserva las formas: un área fina (una
  línea, o una pared entre dos colores) conserva su ancho, y un lado recto
  largo sigue recto. Una esquina redondeada pequeña entre dos lados rectos
  sigue redondeada; una esquina de un píxel sigue en punta. Después use **Arte > Convertir** para crear bordado
  con las formas. Una imagen con un fondo transparente (un logotipo PNG)
  no tiene color de fondo: se calca todo su arte, también una parte que
  toca el borde. Una insignia o un icono con las cuatro esquinas
  transparentes (esquinas redondas) tampoco tiene color de fondo: su marco
  o su placa es parte del arte. Un logotipo tiene sus colores principales: los tonos de
  los bordes suaves de sus formas pasan al color que tienen al lado.
- **Clic para bordar**: haga clic en un área de color de la imagen. Pasa a
  ser un **Clic: relleno** (con sus agujeros), un **Relleno sin
  agujeros**, un **Clic: satén** (columnas de satén por su centro), una
  **Línea central** (una línea de puntada recta por su centro) o un **Clic:
  contorno** (una línea de puntada recta a su alrededor). Elija con los botones junto
  a la herramienta. La herramienta toma el área bajo el puntero: no se
  ajusta a la cuadrícula, a las guías ni a los objetos. La línea central
  de un área con ramas se cose como una red (**Ramificación**), sin corte
  entre las ramas. El arte lineal de Imagen a diseño se cose de la misma
  manera.

## Imagen a diseño

**Arte > Imagen a diseño** (también en la página de inicio) abre el
asistente. Cada paso muestra su resultado a la derecha. Haga clic en
**Siguiente ›** y **‹ Atrás** para ir de un paso a otro. En la vista
previa, use la rueda para el zoom y arrastre con el botón derecho o el
central para desplazar.

### Imagen

Elija la imagen, el **Ancho del diseño** y qué **Crear**:

- **Zonas de color** (un logotipo, un dibujo): rellenos, satenes y
  contornos.
- **Puntada fotográfica** (un retrato, una foto): filas o garabatos cuya
  densidad sigue las luces y sombras de la imagen.
- **Punto de cruz** (un esquema de cruces): una cruz en cada celda de una
  cuadrícula.

Recorte primero la imagen (Arte > Imagen) si solo quiere una parte.

### Fondo

Quite las partes que no deben bordarse:

- **Inteligente > Recortar el motivo**: arrastre un cuadro alrededor del
  motivo, con un poco de fondo alrededor. Después pinte con **Marcar
  conservar** sobre las partes del motivo que se perdieron, y con
  **Marcar quitar** sobre el fondo que se quedó. Cada marca vuelve a
  recortar. En una imagen con un fondo transparente, el cuadro conserva
  toda la imagen que contiene, y **Marcar quitar** quita los colores que
  marque.
- **Por color**: haga clic en un color para quitarlo, **Solo la zona en la
  que hago clic** o **Este color en todas partes**, con una
  **Tolerancia**. **Quitar el color del borde** quita el color más
  frecuente en los bordes de la imagen: funciona bien solo con un fondo
  liso. Si las cuatro esquinas son transparentes, o la mitad del borde o
  más es transparente, no quita nada.
- **A mano**: el **Pincel borrador** y el **Pincel de restaurar**, o una
  **Caja** o un **Lazo** con **Borrar dentro**, **Conservar solo dentro** y
  **Restaurar dentro**.
- **Limpiar**: **Reducir el borde en** quita una franja en el borde del
  recorte (los colores mezclados del fondo antiguo); **Quitar trozos
  menores que** quita los trozos pequeños que quedan y llena los agujeros
  pequeños.

**Deshacer** y **Empezar de nuevo** vuelven atrás.

### Simplificar

- **Detalle (tamaño de un píxel)**: más pequeño da más detalle; más grande da
  formas más simples y menos áreas pequeñas. Para un logotipo (colores
  planos), el asistente elige el detalle que necesitan sus partes finas
  (las letras pequeñas y los espacios entre ellas), de 0,15 a 0,4 mm, y
  **Quitar motas menores que** con él. Cuando usted ajusta uno de los dos,
  ambos se quedan como usted los ajustó. En un logotipo, el detalle decide
  los colores y las áreas; los bordes de las formas y de las puntadas vienen
  de la imagen, así los lados rectos y las esquinas de las letras quedan
  como en la imagen.
- **Quitar motas menores que**: las áreas más pequeñas toman el color de
  alrededor.
- **Suavizar ruido** quita el grano. **Igualar** hace uniformes las áreas
  planas (bloques de JPEG, el grano de un escaneo) y mantiene nítidos los
  bordes.
- **Bordes limpios**.
- **Colores de la carta de hilos**: los colores son hilos de la carta del
  panel Hilos. Si selecciona otra carta o cambia el inventario de hilos,
  el asistente usa los colores nuevos.

### Colores

Defina el número de colores (1 o más). Al principio, un logotipo tiene
el número de sus colores principales, y el número cambia cuando cambia
el fondo, hasta que usted lo defina. Desmarque un color para dejarlo
fuera (sin puntadas), o use **Fusionar en** para unirlo con otro color.
Cada color muestra su hilo de la carta del panel Hilos. Dos colores
claramente distintos reciben dos hilos, también cuando un hilo es el más
cercano a los dos.

### Puntadas

Para cada color, en el orden de bordado (el primero se borda primero,
debajo de los demás), seleccione la puntada: **Automático (satén si es
estrecho)**, **Relleno**, **Satén**, **Contorno** o **Solo arte (sin
puntadas)**. **Bordar antes** y **Bordar después** cambian el orden. Los
ajustes:

- **Superposición**: los rellenos crecen la mitad de esto, para que los
  colores que se tocan se superpongan y no se vea tela entre ellos.
- **Satén automático hasta**: Automático hace un satén de un área
  larga más estrecha que esto. Un área de satén se borda como
  **A satén** (**Arte > Convertir**) borda una forma: una columna si una columna la
  borda bien, si no, una columna para cada trazo, en un orden con pocos
  cortes y con desplazamientos bajo las columnas. Si las columnas no
  cubren el área, es un relleno.
- **Detalles encima hasta**: un detalle pequeño dentro de un área se
  borda encima, y el área no tiene agujero allí.
- **Áreas pequeñas de menos de**: Automático hace de un área más
  pequeña un satén, o una recta si es muy estrecha.
- **Relleno a lo largo de cada área**: cada relleno se borda a lo largo
  del lado largo de su área, y los rellenos que se tocan reciben ángulos
  separados 30° o más.
- **Texto como letras**: con **Auto**, una línea de tres o más letras de
  un color pasa a ser letras desde formas (vea
  [Letras desde formas](lettering-from-shapes)): columnas de satén a lo
  largo de los trazos de cada letra, con pocos cortes. Después puede
  cambiarla como letras. Los agujeros pequeños de las letras (en una R,
  una P o una A) vienen de la imagen, también cuando son más pequeños que
  el detalle. Una palabra de dos letras sobre una línea base también pasa
  a ser letras, si la imagen tiene una línea de texto de su color. Dos
  letras que se tocan (como «mm») son una letra. Las letras con trazos más
  anchos que **Satén automático hasta** se bordan como rellenos. Una línea
  de texto inclinada hasta 45° también pasa a ser letras. Las áreas
  largas con trazos delgados para su altura (los mechones de cabello de
  un dibujo) no son letras.

Con **Auto**, las áreas finas, largas y oscuras (los contornos de un
dibujo) se bordan al final, como rectas o satenes estrechos. Las letras de
una línea de texto no son contornos.

### Puntada fotográfica

Elija el **Estilo** (**Filas**, **Filas de color** o **Garabato**), la
**Distancia entre filas** o **Distancia entre puntos**, el **Ángulo de las
filas**, el **Contraste** y el **Brillo**, y los **Colores de hilo**.

### Punto de cruz

Elija el **Tamaño de celda** y el número de colores de hilo. **Cruces de
tres cuartos en los bordes** suaviza los bordes inclinados. Imprima el
esquema con **Especial > Punto de cruz > Gráfico**.

### Terminar

El paso muestra los números del resultado y las **Comprobaciones**:
muchos cortes, objetos muy pequeños, puntadas largas, hilo que se
acumula, dos colores casi iguales y un hilo casi del color de la tela
(**Color > Color de la tela**; sin color de tela, casi blanco). Ese hilo
se ve poco; su botón omite el color, para que allí se vea la tela. La
imagen del resultado muestra las puntadas sobre el color de la tela.
Defina aquí el **Color de la tela** de la prenda del diseño (una camisa
oscura): la imagen y las comprobaciones lo usan, y **Terminar** lo da al
diseño. **Sin definir** vuelve a no tener color de tela. Una
comprobación puede tener un botón que
cambia los ajustes para corregirla. Con muchos cortes, el botón quita las
áreas pequeñas (menores que **Áreas pequeñas de menos de**) si hay muchas:
cada área pequeña se borda aparte, con sus cortes. En una imagen con
texto, el asistente no ofrece menos detalle, porque las letras pequeñas
necesitan el detalle. Después haga clic en **Terminar**: los
objetos entran en el diseño. **Agrupar los objetos** y **Ocultar la
imagen de fondo** son opciones. Deshacer quita todos los objetos.

Mientras el asistente crea una vista previa, la vista previa muestra
**Trabajando…** y la última imagen. Puede cambiar más ajustes: el
asistente detiene la vista previa antigua y crea una con los ajustes más
nuevos. Si una vista previa tarda demasiado, haga clic en **Parada**.
Cambie un ajuste para crear de nuevo la vista previa.

**Recortar el motivo**, las marcas y **Quitar el color del borde** también
trabajan en segundo plano. La imagen muestra **Trabajando…** hasta que el
cambio termina, y las demás herramientas del paso Fondo esperan.

![El paso Fondo del asistente](patch-background)

## Consejos

- Una foto tiene muchas áreas pequeñas, y cada una necesita un corte si
  ningún color posterior cubre el camino a la siguiente área
  (desplazamiento oculto). Use **Recortar el motivo**, menos detalle y
  motas más grandes, o **Puntada fotográfica**. Vea [Preguntas y
  problemas](troubleshooting).
- Imagen a diseño hace un comienzo. Compruebe después el orden de bordado
  y los objetos, y cámbielos según lo necesite.
