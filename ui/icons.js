'use strict';
const paths = {
  shelf: 'M4 10V4h16v6M2 12h6l2 3h4l2-3h6v7H2zM2 12l2-4m18 4-2-4',
  saveAs: 'M12 5H4v15h15v-7M11 14l1-4 7-7 3 3-7 7z',
  area: 'M4 9V5a1 1 0 0 1 1-1h4m6 0h4a1 1 0 0 1 1 1v4m0 6v4a1 1 0 0 1-1 1h-4m-6 0H5a1 1 0 0 1-1-1v-4M8 12h8m-4-4v8',
  window: 'M3 8h18M6 5.5h.1m3 0h.1M5 3.5h14q2 0 2 2v13q0 2-2 2H5q-2 0-2-2v-13q0-2 2-2z',
  screen: 'M4 4h16q2 0 2 2v10q0 2-2 2H4q-2 0-2-2V6q0-2 2-2M8 21h8m-4-3v3',
  settings:
    'M4 6h4m4 0h8M4 12h9m4 0h3M4 18h3m4 0h9M12 6a2 2 0 1 1-4 0 2 2 0 1 1 4 0M17 12a2 2 0 1 1-4 0 2 2 0 1 1 4 0M11 18a2 2 0 1 1-4 0 2 2 0 1 1 4 0',
  open: 'M3 8V6q0-2 2-2h4l3 3h7q2 0 2 2v2M2 10h20l-2 10H4z',
  close: 'M6 6l12 12M6 18L18 6',
  undo: 'M8 5L3 10l5 5M3 10h11a6 6 0 0 1 6 6v3',
  redo: 'M16 5l5 5-5 5m5-5H10a6 6 0 0 0-6 6v3',
  crop: 'M6 2v15q0 1 1 1h15M2 6h14q2 0 2 2v14',
  pen: 'M4 16L16 4q2-2 4 0t0 4L8 20l-5 1zM14 6l4 4M4 16l4 4',
  arrow: 'M4 20L20 4M8 4h12v12',
  box: 'M3 5h18v14H3z',
  text: 'M5 7V4h14v3M12 4v16m-4 0h8',
  cover: 'M3 6h18v12H3zM4 9h16M4 12h16M4 15h16',
  ocr: 'M4 7V4h4m8 0h4v3M4 17v3h4m8 0h4v-3M8 9h8m-8 3h8m-8 3h5',
  pin: 'M15 3l6 6M16 4l-6 4-4 1 9 9 1-4 4-6M11 14l-8 7',
  copy: 'M9 9h11v12H9zM6 16H4V3h11v3',
  save: 'M12 3v12m-4-4 4 4 4-4M4 15v5h16v-5',
  zoomIn: 'M5 12h14m-7-7v14',
  zoomOut: 'M5 12h14',
  actual: 'M4 6l3-2v16m8-14 3-2v16m-7-9h.1m-.1 4h.1',
};
function paintIcons() {
  document.querySelectorAll('[data-icon]').forEach((node) => {
    const ns = 'http://www.w3.org/2000/svg',
      svg = document.createElementNS(ns, 'svg'),
      p = document.createElementNS(ns, 'path');
    svg.setAttribute('viewBox', '0 0 24 24');
    svg.setAttribute('aria-hidden', 'true');
    p.setAttribute('d', paths[node.dataset.icon]);
    svg.append(p);
    node.prepend(svg);
  });
}
paintIcons();
localize();
