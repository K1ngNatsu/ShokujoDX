---
id: tutorial-stitch-control
title: "Tutorial: controlar las puntadas"
group: tutorials
keywords: tutorial, base, capas propias, filas, desplazamiento, ladrillo, extremos, compensación de tiro, densidad, controlar puntadas, profesional
---
# Tutorial: controlar las puntadas

En este tutorial decide lo que hay debajo de las puntadas y dónde cae cada
punto de aguja: las capas de la base, el dibujo de las filas y el ancho de
una columna. El programa lo hace solo en la mayoría de los diseños. Hágalo a
mano para una tela difícil o un aspecto especial.

## Ajustar la base

1. Haga clic en [Abrir el diseño inicial](sample:stitch-control). Tiene un
   relleno y una columna de satén.
2. Haga clic en **Digitalizar > Seleccionar > Seleccionar** y después en el relleno.
3. En Propiedades del objeto, ponga la **Base** en **Capas propias**. La lista
   muestra las capas que borda ahora el relleno, en el orden de bordado.
4. Haga clic en **Añadir capa**. Al final de la lista hay ahora una capa de
   filas abiertas. Cambie su **Espaciado** y su **Ángulo**, o quítela con la ×.

Un recorrido por el borde sujeta el borde de la forma. Las filas cruzadas
con las de arriba sujetan la tela y levantan el hilo.

## Ajustar las filas

1. Abra la parte **Filas** de Propiedades del objeto.
2. Ponga el **Desplazamiento de las filas** en **Dos pasos**. Los puntos de aguja de
   cada fila caen ahora una parte fija de puntada después de los de la fila
   anterior. 50 % y 50 % hace ladrillos.
3. Ponga los **Extremos de las filas** en **Extremos inclinados**: un punto de aguja en cada
   vuelta, así hay menos agujeros en el borde. Va bien debajo de un borde.

![El relleno con ladrillos y la columna](stitch-control-rows)

## Ajustar la columna

1. Haga clic en la columna roja.
2. Ponga la **Compensación de tiro** en 0,4 mm. La columna se borda más ancha,
   porque sus puntadas encogen la tela.
3. Pulse **Esc**.

## Comprobar

1. Haga clic en **Ver > Mostrar > Aspecto de hilo** y seleccione **Aspecto de hilo** en su
   menú. Acérquese para ver los ladrillos.

Borde una prueba en la tela real antes de usar los ajustes en un pedido.
Para usarlos otra vez, haga un estilo del objeto
(**Bastidor > Tela y estilos**).

## Si no se ve bien

- **No hay una parte «Filas».** El relleno tiene un tipo de puntada sin filas
  rectas. Ponga su tipo de puntada en **Tatami**.
- **El relleno no parece de ladrillos.** Mire los dos números junto a
  **Ida, vuelta**. Los dos deben ser 50 %.

## Siguiente

- [Tutorial: que un diseño se borde bien](tutorial-sew-well)
- [Objetos y puntadas](objects-and-stitches)
- [Tipos de puntada](stitch-types)
