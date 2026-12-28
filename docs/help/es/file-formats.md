---
id: file-formats
title: Formatos de archivo
group: reference
keywords: formato, archivo, extensión, leer, escribir, abrir, importar, exportar, dst, vp3, pes, pec, exp, jef, xxx, sew, hus, shv, tbf, tap, u01, dsb, dsz, 10o, dat, embproj, svg, pdf, ai, emf, wmf, png, jpeg, bmp, tiff, gif, gpl, csv, dxf, zip, inkstitch, ink/stitch
---
# Formatos de archivo

## Archivos de máquina que escribe el programa

| Formato | Máquinas | Colores |
|---|---|---|
| DST | Tajima, la mayoría de las máquinas de varias agujas | no |
| VP3 | Husqvarna Viking, Pfaff | sí |
| PES | Brother, Babylock | sí |
| PEC | Brother (la parte de máquina de PES) | sí |
| EXP | Melco, Bernina | no |
| JEF | Janome | sí |
| XXX | Singer | sí |
| TBF | Tajima, con agujas y colores | sí |
| TAP | Happy | no |
| U01 | Barudan, con la función lenta | no |
| HUS | Husqvarna Viking (una prueba) | sí |
| SEW | Janome (una prueba) | sí |

Para un formato sin colores, **Producir diseño** puede escribir archivos
de colores de hilo (INF, EDR, COL) junto al archivo de máquina. Los
archivos TBF y U01 tienen la aguja de cada color (vea **Bastidor > Agujas**); para DST, TAP y EXP la hoja de trabajo da la secuencia de
agujas que hay que escribir en la máquina. DST y TAP no tienen código de
corte: vea **Bastidor > Ajustes de la máquina**.

**HUS** y **SEW** son una prueba: el programa y otro lector leen bien estos
archivos, pero ninguna máquina ha bordado uno todavía. Use VP3 para una
Husqvarna Viking y JEF para una Janome si la máquina los lee, y pruebe un
archivo HUS o SEW primero en un retal. En los dos, una parada es un cambio
de color al mismo color. Un archivo SEW tiene como máximo 12 colores, y una
parada cuenta como uno: el programa lo dice y no escribe un diseño con más.
Un archivo SEW no tiene código de corte: la máquina corta el hilo en un
salto largo.

## Archivos de máquina que lee el programa

**Archivo > Abrir** y **Arte > Importar** leen estos formatos, como
objetos de puntadas:

DST, VP3, PES, PEC, EXP, JEF, XXX, SEW, HUS, SHV, TBF, TAP, DSB, DSZ,
10O, 100, U01, DAT, EXY, FXY, GT, STX, PHB, PHC, BRO, EMD, INB, JPX, KSM,
MAX, MIT, NEW, PCD, PCQ, PCS, PCM, SPX, STC, ZHS y ZXY.

Un archivo de máquina tiene penetraciones de aguja, no formas. Para
escalarlo y conservar la densidad, use **Arte > Convertir > Reconocer
objetos** (objetos de puntada recta, columnas de satén y rellenos con sus
ajustes) o **Reconocer contornos** (rellenos del área).

## Archivos de Ink/Stitch

Ink/Stitch guarda sus ajustes en archivos SVG. **Archivo > Abrir** abre un
archivo SVG de Ink/Stitch como un diseño nuevo, y **Arte > Importar**
añade sus objetos al diseño abierto. Las formas se convierten en objetos
con sus tipos de puntada y sus ajustes:

- Rellenos: tatami, contorno, guiado, circular, meandro, punto de cruz y
  degradado lineal, con el ángulo, la separación de filas, el largo de
  puntada y el refuerzo.
- Columnas de satén: los rieles y los peldaños, la separación, la
  compensación de tiro y el refuerzo.
- Líneas: puntada recta, puntada triple, zigzag, onda y puntadas manuales.
- Comandos: corte, parada, los puntos de inicio y de fin y el punto
  objetivo. Una forma o una capa que Ink/Stitch no cose se convierte en un
  objeto vectorial.

Los colores de hilo son los colores de las formas. Si el archivo nombra
una paleta de hilos que es una carta del programa, los hilos reciben sus
nombres y números. Un ajuste que el programa no lee aparece en las notas
que se muestran al abrir el archivo.

**Producción > Exportar para Ink/Stitch** (también en el menú Archivo) escribe
el diseño como un archivo SVG de Ink/Stitch: rellenos, columnas de satén,
líneas, letras (las partes de sus letras) y aplicaciones (las líneas de
colocación, las líneas de fijación y las columnas de cubierta, con una
parada tras cada paso), con sus ajustes y comandos. Las notas indican los
objetos y los ajustes que Ink/Stitch no tiene. **Letras > Fuentes > Fuente
de Ink/Stitch…** convierte una fuente de letras de Ink/Stitch: vea
[Letras](lettering).

## Otros archivos

| Archivo | Leer | Escribir | Uso |
|---|---|---|---|
| EMBPROJ | sí | sí | El proyecto de este programa: todos los objetos y ajustes. |
| SVG | sí | sí | Arte vectorial y diseños de Ink/Stitch de entrada; contornos, la imagen del diseño y archivos de plóter de salida. |
| PDF | sí | sí | Arte vectorial de entrada; contornos, hojas de trabajo, gráficos y plantillas de salida. |
| AI, EPS, PS, EMF, WMF | sí | EPS, EMF | Arte vectorial. |
| SVGZ, PLT (HPGL), CGM | sí | no | Arte vectorial: un archivo SVG comprimido, un archivo de trazador, una imagen CGM binaria. |
| CDR | no | no | Sin descripción pública: guarde el archivo como SVG, PDF o EPS. |
| PNG, JPEG, BMP, TIFF, GIF | sí | PNG, GIF | Imágenes de fondo de entrada; imágenes del diseño y GIF animados de salida. |
| DXF | sí | sí | Dibujos de entrada, como arte o como boceto; contornos, archivos de plóter de apliques y plantillas de strass de salida. |
| CSV | sí | sí | Cartas de hilos, nombres de equipo y las existencias de hilo de entrada; propiedades del diseño, la lista de diseños, las existencias y los hilos por comprar de salida. |
| GPL | sí | no | Cartas de hilos (paletas de GIMP). |
| EMBFONT, BDF, FON | sí | EMBFONT | Fuentes de bordado y alfabetos; fuentes de mapa de bits. |
| TTF, OTF | sí | no | Fuentes TrueType y OpenType del ordenador. |
| ZIP | sí | sí | Paquetes de recursos; los archivos de Enviar por correo. |

## Proyectos y versiones anteriores del programa

Un proyecto (EMBPROJ) se abre en una versión anterior del programa si esa
versión puede bordarlo de la misma forma. Si el diseño tiene un ajuste que la
versión 0.9.0 no conoce, por ejemplo puntadas de satén repetidas, puntadas de
remate propias o letras con su propio hilo, esa versión dice que el archivo es
más nuevo y no lo abre. No conoce una segunda imagen de fondo ni las imágenes
de telas: abre el diseño sin ellas y, si lo guarda, se pierden.

## Nombres de máquinas y formatos

Los nombres de máquinas, formatos de archivo y marcas de hilo de este
programa son marcas de sus propietarios. Solo indican qué archivos lee y
escribe el programa. Los fabricantes no han probado ni aprobado el
programa. Pruebe cada diseño nuevo primero en un retal.
