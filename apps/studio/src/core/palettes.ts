// The ready-made palettes of the Music mode. Each one holds 8 colors: a pick spreads over the 8.

const PALETTES: readonly (readonly string[])[] = [
  // Seasons.
  ["#ff6fb5", "#ffa0d0", "#ffe45c", "#d4f56b", "#6ee07a", "#5cc8ff", "#a98bff", "#ffd6ea"],
  ["#ff3b30", "#ff8a00", "#ffd60a", "#34e07a", "#00d4c8", "#00a8ff", "#ff4fa3", "#fff3b0"],
  ["#8b1e00", "#c43a00", "#e86a00", "#ffa31a", "#d9b300", "#8a8f00", "#a83232", "#ff5a1f"],
  ["#ffffff", "#d4ecff", "#8fd3ff", "#3d9bff", "#1a4dff", "#7a6bff", "#b8c8ff", "#00e0ff"],
  // Holidays.
  ["#ff6a00", "#ff8c00", "#ffb000", "#7a00ff", "#a300ff", "#39ff14", "#c800ff", "#ff3d00"],
  ["#d10000", "#ff1a1a", "#ffcc33", "#fff4e0", "#33cc33", "#00a32a", "#006b1f", "#ff4040"],
  ["#ff0040", "#ff2e6a", "#ff5c8a", "#ff8fb0", "#ffc2d4", "#c8003a", "#ff3db0", "#ffffff"],
  ["#ffb3d9", "#ffd6a5", "#fff3a3", "#caffbf", "#9bf6ff", "#a0c4ff", "#bdb2ff", "#ffc6ff"],
  ["#ffd700", "#ffc300", "#fff4c2", "#ffffff", "#c0c8ff", "#8a6bff", "#ff3db0", "#00e5ff"],
  ["#ff0080", "#ffcc00", "#00d4ff", "#7a00ff", "#00ff66", "#ff6a00", "#ff00ff", "#00ffcc"],
  ["#ffb000", "#ff8000", "#ff4d00", "#ff0066", "#d1009e", "#8a00ff", "#ffd700", "#ff3d8b"],
  // Places and styles.
  ["#00e0d0", "#00b3ff", "#0066ff", "#fff0b3", "#ffd27a", "#ff9f6b", "#00ffb3", "#66f0ff"],
  ["#ff7a00", "#ff9a3d", "#ffb870", "#ffd6a5", "#e0603a", "#c0402a", "#ff5c3d", "#ffe4c2"],
  ["#00ff66", "#00cc44", "#66ff00", "#ffcc00", "#ff6a00", "#00b38f", "#ccff33", "#ff3366"],
  ["#ff00aa", "#ff3d7f", "#ff8a00", "#ffd000", "#00e5ff", "#3d4dff", "#8a00ff", "#ff4fd8"],
  ["#ff0000", "#00ff00", "#0000ff", "#ffff00", "#ff00ff", "#00ffff", "#ff8000", "#8000ff"],
  // Gradients.
  ["#ff1a00", "#ff3300", "#ff4d00", "#ff6600", "#ff8000", "#ff9900", "#ffb300", "#ffcc00"],
  ["#7a2cff", "#b02cff", "#ff2d95", "#ff4a5a", "#ff6b2e", "#ff8f1f", "#ffb21a", "#ffd23f"],
  ["#001aff", "#0040ff", "#0066ff", "#008cff", "#00b3ff", "#00ccee", "#00e0d0", "#00f0b0"],
  ["#007a3d", "#00933f", "#12a63a", "#3dba2e", "#66c922", "#8ed81a", "#b5e61a", "#d4f03a"],
  ["#00ff9c", "#00f0c8", "#00d4ff", "#00a0ff", "#4a6bff", "#8a4dff", "#c040ff", "#ff3df0"],
  ["#ff0000", "#ff8000", "#ffe000", "#40ff00", "#00ffc0", "#0080ff", "#4000ff", "#ff00c0"],
  ["#ff00ff", "#cc00ff", "#7a00ff", "#2a2aff", "#00aaff", "#00ffff", "#00ff88", "#ccff00"],
  ["#ff00aa", "#e000c8", "#b000e6", "#7a1aff", "#3d4dff", "#0080ff", "#00b3ff", "#00e5ff"],
  ["#ff3b6b", "#ff6a3d", "#ffa31a", "#ffd21a", "#a8e61a", "#2ee66b", "#00d4b0", "#00b0e6"],
  ["#ff4fa3", "#ff6fb5", "#ff8fc7", "#ffa8d6", "#c8a8ff", "#a0c4ff", "#8de0ff", "#9fffe0"],
  ["#b30047", "#d6003d", "#f00030", "#ff1a1a", "#ff4010", "#ff6608", "#ff8c00", "#ffb000"],
  ["#b32400", "#cc3d00", "#e05a00", "#f07800", "#ff9900", "#e6a800", "#c9a400", "#a89a00"],
  ["#001060", "#001a80", "#0030a0", "#0050b8", "#0070c8", "#0090d0", "#00acc8", "#00c4b8"],
  ["#1a0066", "#33008a", "#5200a8", "#7a00bf", "#a300cc", "#c800c0", "#e6009e", "#ff1a75"],
  ["#5a0080", "#7a0099", "#9a00a8", "#b800b0", "#d1009e", "#e6008a", "#f51a75", "#ff3d66"],
  ["#ff5c8a", "#ff73a0", "#ff8ab3", "#ffa0c4", "#ffb6d3", "#ffc9df", "#ffdbe9", "#ffecf3"],
  ["#ff6f61", "#ff7f66", "#ff906b", "#ffa070", "#ffb07a", "#ffbf88", "#ffcf99", "#ffdeb0"],
  ["#00e6a0", "#26eb9a", "#4cf094", "#73f48d", "#99f786", "#bff97f", "#e0fa78", "#fff070"],
  ["#ffffff", "#e6f6ff", "#ccecff", "#b3e2ff", "#8fd3ff", "#66c2ff", "#3daeff", "#1a94ff"],
  ["#ff6a00", "#ff7c1a", "#ff8e33", "#ffa04d", "#ffb266", "#ffc285", "#ffd2a3", "#ffe2c2"],
  ["#ffb46b", "#ffc58f", "#ffd6aa", "#ffe4c8", "#fff1e0", "#ffffff", "#e8f0ff", "#d4e4ff"],
  // Shades of one hue.
  ["#c0001a", "#e0001f", "#ff0022", "#ff2a3d", "#ff4a55", "#ff6a6a", "#ff8a85", "#ffaaa0"],
  ["#ff8c00", "#ff9f0a", "#ffb214", "#ffc21f", "#ffd12e", "#ffde45", "#ffe866", "#fff08f"],
  ["#00a35a", "#00b862", "#00cc6a", "#1ad97a", "#3de68c", "#66f0a0", "#8ff7b8", "#b8fcd0"],
  ["#007a80", "#00949c", "#00adb5", "#00c4cc", "#1ad6dd", "#47e3e8", "#75eef0", "#a3f7f8"],
  ["#0010c0", "#0022e0", "#0033ff", "#1f55ff", "#3d75ff", "#5c94ff", "#7ab0ff", "#99c9ff"],
  ["#6a00c0", "#7f00dd", "#9400ff", "#a526ff", "#b54dff", "#c473ff", "#d299ff", "#e0bfff"],
  ["#c0006a", "#dd007a", "#ff0a8c", "#ff2e9e", "#ff52b0", "#ff75c2", "#ff99d4", "#ffbde6"],
];

/** Each color of the first half, then its match in the second half: two neighbors are never close. */
function mix(colors: string[]): string[] {
  const half = Math.ceil(colors.length / 2);
  return colors.slice(0, half).flatMap((color, at) => {
    const other = colors[at + half];
    return other === undefined ? [color] : [color, other];
  });
}

/** The ready-made palettes with `count` colors each, spread over the 8 and mixed. `count` runs from 1 to 8. */
export function presets(count: number): string[][] {
  return PALETTES.map((colors) => {
    const last = colors.length - 1;
    if (count <= 1) return [colors[Math.round(last / 2)] ?? "#ffffff"];
    return mix(Array.from({ length: count }, (_, at) => colors[Math.round((at * last) / (count - 1))] ?? "#ffffff"));
  });
}
