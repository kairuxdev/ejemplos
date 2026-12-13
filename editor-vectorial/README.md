# Editor Vectorial Kairux

Aplicación real de validación de la Fase 06D (cobertura
vectorial GPU nativa). Dibuja una composición vectorial con
la API pública (rellenos con ambas reglas de relleno,
trazos con uniones/extremos redondos, gradiente de
varias paradas, transformaciones de canvas y muchos paths
pequeños únicos) y permite cambiar en vivo el modo de
cobertura con el botón «Modo»: Auto, GPU (compute
shaders) o Híbrido (rasterización CPU + subida de máscara).

- Escritorio (CPU por defecto): `cargo run`
- Android (host con Vulkan): `kairux build android` desde
  el CLI, o `platforms/android/build.sh project <ruta>`
  desde el repo `kairux`.

Validada en escritorio (render --ppm) y en dispositivo
físico Adreno 619 (Vulkan): los tres modos, mover,
densidad y tema ejercitados con capturas reales.
