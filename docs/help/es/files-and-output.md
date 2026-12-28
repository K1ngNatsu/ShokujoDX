---
id: files-and-output
title: Archivos y salida
group: production
keywords: abrir, guardar, proyecto, embproj, copia de seguridad, recuperar, fallo, importar, exportar, archivo de máquina, formato, dst, pes, vp3, usb, memoria, enviar, correo, zip, producir diseño, hoja de trabajo, hoja de aprobación, pdf, imprimir, imagen, png, svg, csv, código de barras, archivos de colores de hilo, inf, edr, col, lotes, cola, exportaciones, miniatura, icono, explorador, finder
---
# Archivos y salida

## Proyectos y archivos de máquina

- Un **proyecto** (`.embproj`) conserva todos los objetos y ajustes.
  **Archivo > Guardar** ([Ctrl+S](key:Save)) lo guarda; **Guardar como** lo guarda con
  un nombre nuevo.
- Un **archivo de máquina** (DST, PES, VP3 y otros) solo tiene las
  puntadas, los colores (en la mayoría de los formatos) y las funciones de
  máquina. Conserve el proyecto para hacer cambios.
- **Archivo > Abrir** abre un proyecto, o un archivo de máquina como
  objetos de puntadas. El programa lee unos 40 formatos de máquina; vea
  [Formatos de archivo](file-formats).
- **Archivo > Diseños recientes** abre un diseño que usó antes.
- **Archivo > Cerrar** y **Cerrar todo** cierran diseños. El programa
  pregunta primero por cada diseño con cambios.

## Copias de seguridad

El programa guarda una copia de seguridad de cada diseño con cambios cada
2 minutos (**Opciones > Copia de seguridad automática**). Si el programa se
detiene, la ventana **Recuperar diseños** muestra las copias en el
siguiente inicio. Un informe de fallo va a la carpeta `crashes` de los
ajustes; **Ayuda > Acerca de** muestra dónde está.

## Pestañas abiertas y un programa

Al salir, el programa conserva los diseños abiertos con sus cambios sin
guardar, y no pregunta nada. En el siguiente inicio, las pestañas se
abren de nuevo, con la misma pestaña delante y la misma vista
(**Opciones > Pestañas abiertas**). Dos diseños lado a lado vuelven lado a
lado. Después de un fallo, la ventana
**Recuperar diseños** muestra las copias como antes.

Un archivo que abre mientras el programa se ejecuta (doble clic, **Abrir
con**, la línea de comandos) se abre en una pestaña nueva de ese
programa, y el programa pasa al frente (**Opciones > Archivos**). Para
iniciar un segundo programa, inícielo con `--new-window`.

## Exportar un archivo de máquina

**Producción > Exportar** ([Ctrl+E](key:Export), o Archivo > Exportar archivo de máquina)
escribe las puntadas para la máquina. La ventana muestra el **Formato**
(el formato de la máquina es el predeterminado), el bastidor, el tamaño,
las puntadas, colores, cortes y paradas, la combinación de colores y el
tiempo de bordado.

| Formato | Máquinas |
|---|---|
| DST | Tajima, la mayoría de las máquinas de varias agujas |
| VP3 | Husqvarna Viking, Pfaff |
| PES | Brother, Babylock |
| PEC | Brother (la parte de máquina de PES) |
| EXP | Melco, Bernina |
| JEF | Janome |
| XXX | Singer |
| TBF | Tajima, con agujas y colores |
| TAP | Happy |
| U01 | Barudan, con la función lenta |
| HUS | Husqvarna Viking (una prueba) |
| SEW | Janome (una prueba) |

![La ventana Exportar archivo de máquina](to-machine-export)

## Enviar a USB

- **Producción > Enviar a USB** escribe el diseño en el formato de la máquina
  en la memoria USB de la máquina, y lo vuelve a leer para comprobarlo. La
  primera vez, elija la memoria y la carpeta.
- **Producción > Enviar a otra memoria USB** elige otra vez la memoria y
  la carpeta. El programa las conserva para cada máquina.

## Enviar por correo

**Producción > Enviar por correo** pone el archivo de máquina, el proyecto y
una imagen en un archivo zip junto al diseño, y abre el programa de
correo. Adjunte el archivo zip al mensaje.

## Producir diseño

**Producción > Producir diseño** crea todos los archivos de producción en un
paso, en una carpeta:

- los **Archivos de máquina** (uno o más formatos) y el archivo de
  proyecto; un diseño en colocaciones tiene un archivo de máquina para cada
  colocación (nombre_1, nombre_2, …);
- la **Hoja de trabajo de producción** y la **Hoja de aprobación** (PDF),
  con un **Código de barras en la hoja de trabajo** si lo quiere, y el
  tamaño del **Papel**;
- la **Hoja de combinaciones de colores** (PDF): una imagen y los hilos de
  cada combinación;
- las **Láminas de color** (PDF): una imagen para cada hilo, en el orden de
  costura. El hilo de la imagen tiene su color, las demás puntadas se ven
  tenues;
- la **Imagen del diseño** (PNG, con el aspecto de hilo 3D si lo quiere) y
  (SVG);
- las **Propiedades del diseño** (CSV);
- los **Archivos de colores de hilo** (INF, EDR, COL) para DST y los otros
  formatos sin colores;
- la **Plantilla de strass** (SVG, PDF), para un diseño con piedras.

Tres botones arriba eligen los archivos: **Para mi máquina** (los archivos
de máquina y el proyecto), **Para el taller** (también la hoja de producción
y una imagen) y **Para el cliente** (también la hoja de aprobación y una
imagen). **Detalles** tiene todos los archivos uno por uno. El programa
conserva su elección para la próxima vez. El trabajo va a la cola; el panel
**Exportaciones** lo muestra, así puede seguir trabajando. Vea [Tutorial:
salida para la producción](tutorial-output).

### Nombres de archivo y perfiles guardados

- **Detalles** también define los nombres: **Texto antes de los nombres** y
  un **Número correlativo** después del nombre o en su lugar. El programa
  sigue contando y salta los números de los archivos que están en la
  carpeta. El archivo de proyecto conserva su propio nombre.
- **Perfil**, arriba, guarda los ajustes de la ventana con un nombre, por
  ejemplo uno para cada máquina. **Guardar como** crea un perfil; este
  conserva los archivos, los nombres y la carpeta. Un "*" indica que los
  ajustes son distintos del perfil.
- **Producción > Producir ahora** crea los archivos otra vez sin ventana,
  en la carpeta del perfil o de la última producción.
  El diseño sigue en su propio archivo, y la carpeta recibe una copia.

### Una parte del diseño

**Diseño** en la ventana Producir diseño y en **Exportar archivo de
máquina** elige los **Objetos seleccionados**, **Solo el bordado** o **Solo
el strass**, por ejemplo para bordar otra vez un nombre. La parte se borda
en su lugar del bastidor. Para una parte no se escribe el archivo de
proyecto.

## La hoja de trabajo y la hoja de aprobación

**Producción > Vista previa de impresión** muestra la **Hoja de trabajo de
producción** y la **Hoja de aprobación**, página por página. **Notas para
las hojas de trabajo** añade texto, por ejemplo el trabajo, el cliente, la
tela y la aguja. **Guardar PDF** escribe las hojas; para imprimir,
imprima el PDF desde un visor de PDF.

Los botones de arriba muestran dos hojas más: la **Hoja de combinaciones de
colores** y las **Láminas de color**. Una combinación se imprime si **En
las hojas** está marcado para ella en el panel Hilos.

La hoja de trabajo tiene el tamaño, las puntadas, el tiempo de bordado, el
bastidor y el lugar del diseño, cada color y parada, la tela, la
entretela y el recubrimiento, una imagen, y el orden de trabajo de los
strass.

Si el diseño tiene un producto (**Producción > Producto**), la hoja de
aprobación tiene una segunda página con el diseño en el producto: un
lado, o la delantera sobre la espalda si **Ambos lados en la imagen**
está activo. Para hacer la hoja de aprobación sin la página del
producto, desactive **Con el producto** en la salida del diseño.

![La página del producto de la hoja de aprobación](quote-approval)

## Su empresa en las hojas

**Producción > Ajustes de las hojas** tiene los ajustes para todas las
hojas de todos los diseños:

- **Empresa**, **Dirección** y **Logotipo**: aparecen arriba en la hoja de
  trabajo, la hoja de aprobación y el presupuesto. La hoja de enmarcado,
  las plantillas, el gráfico y el catálogo tienen el nombre de la empresa
  en el margen superior.
- **Condiciones**: en la hoja de aprobación y el presupuesto, encima de
  las líneas para firmar.
- **Papel**: Carta o A4.
- **Detalles**: las partes que se imprimen (por ejemplo sin **Precio** o
  sin **Archivos**), **Todas las combinaciones de colores** y el **Texto
  del código de barras**. Ese texto puede tener campos, por ejemplo
  `{order}/{customer}`; la flecha de al lado los añade. Si está vacío, el
  código de barras tiene el número de pedido o, si no, el nombre de
  archivo.

### Archivos de otro diseño

El programa no escribe encima de los archivos de otro diseño. **Producir
diseño**, **Producir ahora** y **Producir
colocaciones** preguntan antes: dé otro nombre, o
permita reemplazar los archivos. Una parte y la **Producción por lotes**
toman un nombre libre, por ejemplo "rose part 2" o "rose (2)". El programa
recuerda qué archivos escribió para cada diseño, también después de
reiniciarlo. Un archivo que otro programa cambió después no es uno de
ellos.

## Producción por lotes

**Producción > Producción por lotes** crea los archivos de Producir diseño
para muchos archivos de proyecto y de máquina a la vez. La biblioteca de
diseños también puede producir los diseños seleccionados.

## Otros archivos

- **Producción > Guardar imagen**: una imagen PNG de todo el diseño, de la
  vista actual o de un área que arrastra en el lienzo.
- **Producción > Exportar SVG**: la imagen del diseño como SVG, las puntadas
  como líneas en los colores de hilo, a tamaño real.
- **Producción > Exportar contornos**: las formas como SVG, PDF,
  EPS, DXF o EMF.
- **Digitalizar > Archivo de plóter**: las líneas de corte de las piezas
  de aplique (SVG, DXF): la línea de corte con su distancia, o el contorno.
- **Digitalizar > Hoja de patrones**: las piezas de aplique a tamaño real en
  papel, con números (PDF).
- **Especial > Plantilla**: la plantilla de strass (SVG, DXF, PDF).
- **Especial > Gráfico**: el gráfico de punto de cruz (PDF).
- **Bastidor > Plantilla del bastidor**: el campo del bastidor a tamaño real
  (PDF).

## Imágenes en el administrador de archivos

Después de la instalación, el administrador de archivos (Explorer, Finder,
el administrador de archivos de Linux) muestra la imagen de cada archivo
de diseño como su icono: proyectos y archivos de máquina.

## Consejos

- Compruebe el formato de su máquina (la lista Máquina de la pestaña
  **Bastidor**). La mayoría de las máquinas domésticas solo leen su propio
  formato.
- Compruebe la carpeta de la memoria USB. Enviar a USB usa la carpeta de
  su máquina.
- Vea [Preguntas y problemas](troubleshooting) si la máquina no lee el
  archivo.
