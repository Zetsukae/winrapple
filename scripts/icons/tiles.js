// winrapple's program icons (variant C, the one it comes with): one rounded tile for all of them, a colour per program
// and one plain symbol. Own drawings, no Apple artwork. Used by ../make-icons.mjs together with art.js.
  const TILES = { // top and bottom of the tile
    "app": ["#FFFFFF", "#E4E8EF"], "explorer": ["#5CC3FF", "#0A78F0"], "settings": ["#A4A8B1", "#5F636D"],
    "topbar": ["#7F7DF5", "#4744C9"], "oxid-settings": ["#7F7DF5", "#4744C9"], "wiztree": ["#CE86FA", "#8E3BDB"],
    "photoview": ["#FF9A76", "#F0386B"], "rtaskmgr": ["#4FDB74", "#12A344"], "rust-search": ["#4AA8FF", "#0A5FE0"],
    "notepad": ["#FFD65A", "#F7A90C"], "calc": ["#55565C", "#232427"], "regedit": ["#45CFC4", "#0D8C94"],
    "events": ["#FFB64A", "#F07A0C"], "devices": ["#8094B5", "#465878"], "disks": ["#B9BEC8", "#767C89"],
    "player": ["#FF6FA8", "#D61F6E"], "notify": ["#FF7A66", "#E22B32"], "reshell": ["#6C7BF2", "#3540B8"],
    "debloat": ["#5AD88A", "#128F55"], "purge": ["#FF6B62", "#C9202B"], "rs-du": ["#4FD0E8", "#0E86B4"],
    "rs-shell": ["#4B4C55", "#1B1C21"], "shortcuts": ["#62D0F5", "#1488C8"], "lyrics": ["#FF7D8E", "#D92A55"]
  };

  // a square with continuous corners: |x|^5 + |y|^5 = 28^5 around the middle
  const TILE = Array.from({ length: 120 }, (_, i) => {
    const a = i / 120 * Math.PI * 2, p = v => 32 + 28 * Math.sign(v) * Math.abs(v) ** (2 / 5);
    return `${i ? "L" : "M"}${p(Math.cos(a)).toFixed(2)} ${p(Math.sin(a)).toFixed(2)}`;
  }).join("") + "Z";

  const cog = (n, out, inn) => Array.from({ length: n }, (_, i) => [[inn, -.27], [out, -.17], [out, .17], [inn, .27]].map(([r, d], k) => {
    const a = (i + d) / n * Math.PI * 2;
    return `${i || k ? "L" : "M"}${(32 + Math.cos(a) * r).toFixed(2)} ${(32 + Math.sin(a) * r).toFixed(2)}`;
  }).join("")).join("") + "Z";

  // I: the symbol's colour (white, dark on a theme's pale accent); T: the tile's own, for holes in the symbol
  const I = "{{tileInk}}", T = "{{tileBot}}";
  const line = (d, w, more = "") => `<path d="${d}" fill="none" stroke="${I}" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round" ${more}/>`;
  const box = (x, y, w, h, r, more = "") => `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${r}" fill="${I}" ${more}/>`;
  const dot = (x, y, r, more = "") => `<circle cx="${x}" cy="${y}" r="${r}" fill="${I}" ${more}/>`;
  const HALF = 'fill-opacity="0.5"';

  const SYMBOLS = {
    // four panes, one of them a leaf
    "app": `<rect x="15" y="15" width="15.5" height="15.5" rx="4" fill="#2E90FF"/><rect x="15" y="33.5" width="15.5" height="15.5" rx="4" fill="#2E90FF"/>
      <rect x="33.5" y="33.5" width="15.5" height="15.5" rx="4" fill="#2E90FF"/><path d="M33.5 30.5V25A10 10 0 0 1 43.5 15H49v5.5a10 10 0 0 1-10 10Z" fill="#35C759"/>`,
    "explorer": `<path d="M14 21.5a4 4 0 0 1 4-4h8.2a4 4 0 0 1 2.9 1.2l2.4 2.5H46a4 4 0 0 1 4 4V34H14Z" fill="${I}" fill-opacity="0.55"/>` + box(14, 25.5, 36, 21.5, 4.2),
    "settings": `<path d="${cog(10, 19.5, 15.6)}" fill="${I}" stroke="${I}" stroke-width="1.6" stroke-linejoin="round"/><circle cx="32" cy="32" r="10.6" fill="${T}"/>` + dot(32, 32, 5),
    "topbar": box(13, 16.5, 38, 31, 5.5, 'fill-opacity="0.42"') + box(17.5, 35, 29, 9, 3.6) + [24, 32, 40].map(x => `<circle cx="${x}" cy="39.5" r="2.3" fill="${T}"/>`).join(""),
    "oxid-settings": line("M17 23.5h30M17 40.5h30", 4.2, 'stroke-opacity="0.5"') + dot(26, 23.5, 6.2) + dot(38.5, 40.5, 6.2),
    "wiztree": box(14, 15, 18, 34, 4) + box(34.5, 15, 15.5, 19, 4, 'fill-opacity="0.72"') + box(34.5, 36.5, 15.5, 12.5, 4, HALF),
    // the tile itself is the picture
    "photoview": `<circle cx="42.5" cy="22" r="6" fill="${I}" fill-opacity="0.95"/><path d="M2 53 22 29.5Q24.5 26.8 27 29.5L50 62H2Z" fill="${I}" fill-opacity="0.92"/><path d="M26 62 41 42Q43.5 39.2 46 42L62 60v4Z" fill="${I}" fill-opacity="0.6"/>`,
    "rtaskmgr": line("M12.5 34H20.5L26 20.5 34.5 45 40.5 30 43 34H51.5", 4.6),
    "rust-search": `<circle cx="28.5" cy="28.5" r="11.5" fill="${I}" fill-opacity="0.28"/><circle cx="28.5" cy="28.5" r="11.5" fill="none" stroke="${I}" stroke-width="4.8"/>` + line("M37.6 37.6 47.5 47.5", 6),
    "notepad": `<path d="M16 66V21.5a4.5 4.5 0 0 1 4.5-4.5h23a4.5 4.5 0 0 1 4.5 4.5V66Z" fill="#FFFFFF"/><path d="M22.5 26.5h19M22.5 35h19M22.5 43.5h11" stroke="#8A8F99" stroke-width="3.4" stroke-linecap="round"/>`,
    "calc": box(15.5, 14, 33, 10.5, 3.4, 'fill-opacity="0.9"') + [31.5, 43.5].flatMap(y => [20, 32].map(x => dot(x, y + 0.5, 4.6, HALF))).join("") + [32, 44].map(y => `<circle cx="44" cy="${y}" r="4.6" fill="{{tilePop}}"/>`).join(""),
    "regedit": line("M23 32H32M41 20.5H36a4 4 0 0 0-4 4v15a4 4 0 0 0 4 4h5", 3.2, 'stroke-opacity="0.6"') + box(13.5, 26, 12, 12, 3.4) + box(38.5, 14.5, 12, 12, 3.4) + box(38.5, 37.5, 12, 12, 3.4),
    "events": [20.5, 32, 43.5].map((y, i) => dot(18.5, y, 3.6) + box(27, y - 2.1, i === 1 ? 16 : 23, 4.2, 2.1, i ? 'fill-opacity="0.7"' : "")).join(""),
    "devices": box(12, 17, 32, 22.5, 4, 'fill-opacity="0.6"') + box(21, 43.5, 14, 3.8, 1.9, 'fill-opacity="0.6"') + `<rect x="35.5" y="24.5" width="17.5" height="25.5" rx="5" fill="${T}"/>` + box(37.5, 26.5, 13.5, 21.5, 3.4),
    "disks": `<path d="M20.5 17h23a4 4 0 0 1 3.8 2.8L51 33H13l3.7-13.2A4 4 0 0 1 20.5 17Z" fill="${I}" fill-opacity="0.55"/>` + box(13, 31, 38, 16, 4.5) + `<circle cx="43.5" cy="39" r="2.8" fill="{{tileOn}}"/><path d="M19.5 39h12" stroke="${T}" stroke-width="3" stroke-linecap="round"/>`,
    "player": `<path d="M25.5 20.5v23L45.5 32Z" fill="${I}" stroke="${I}" stroke-width="5" stroke-linejoin="round"/>`,
    "notify": `<path d="M32 14.5a11 11 0 0 0-11 11v7.6l-3.4 5.4a2.4 2.4 0 0 0 2 3.7h24.8a2.4 2.4 0 0 0 2-3.7L43 33.1V25.5a11 11 0 0 0-11-11Z" fill="${I}"/>` + line("M27.8 47.2q4.2 3.4 8.4 0", 3.6),
    "reshell": box(23, 15.5, 28, 22, 4.5, HALF) + box(13, 24.5, 30, 24, 4.5) + `<path d="M18.5 31h9" stroke="${T}" stroke-width="3" stroke-linecap="round"/>`,
    "debloat": `<path d="M32 13.5 47.5 19v12.2c0 9-6.2 15.3-15.5 19.3-9.3-4-15.5-10.3-15.5-19.3V19Z" fill="${I}" stroke="${I}" stroke-width="2" stroke-linejoin="round"/><path d="M25 32l5 5 9.5-10.5" fill="none" stroke="${T}" stroke-width="4.4" stroke-linecap="round" stroke-linejoin="round"/>`,
    "purge": line("M15.5 20.5h33M27 15.5h10", 4.2) + `<path d="M19 25.5h26l-1.7 20.3a4 4 0 0 1-4 3.7H24.7a4 4 0 0 1-4-3.7Z" fill="${I}"/><path d="M28 31.5l.6 11.5M36 31.5l-.6 11.5" stroke="${T}" stroke-width="3" stroke-linecap="round"/>`,
    "rs-du": `<circle cx="32" cy="32" r="13.5" fill="none" stroke="${I}" stroke-opacity="0.42" stroke-width="8"/><path d="M32 18.5A13.5 13.5 0 1 1 18.9 35.3" fill="none" stroke="${I}" stroke-width="8"/>`,
    "rs-shell": line("M17.5 22 27 31.5 17.5 41", 5) + `<path d="M32.5 42.5h14" stroke="{{tileOn}}" stroke-width="5" stroke-linecap="round"/>`,
    // a key with the arrow of Shift
    "shortcuts": box(14.5, 17.5, 35, 33, 8, HALF) + box(14.5, 14, 35, 32, 8) + `<path d="M32 21 23 30.5h4.8V38h8.4v-7.5H41Z" fill="${T}" stroke="${T}" stroke-width="2" stroke-linejoin="round"/>`,
    "lyrics": `<ellipse cx="22.5" cy="43" rx="6.5" ry="5.4" transform="rotate(-16 22.5 43)" fill="${I}"/>` + line("M27.4 42V17.5", 3.8) + line("M35 21h13M35 30h13M35 39h8", 4, 'stroke-opacity="0.72"')
  };

  function tilePalette(id, own, pal) {
    const [top, bot] = own ? TILES[id] : [pal.accHi, pal.accLo];
    return { tileTop: top, tileBot: bot, tileInk: own ? "#FFFFFF" : pal.onAcc, tilePop: own ? "#FF9F0A" : pal.onAcc, tileOn: own ? "#30D158" : pal.onAcc };
  }

  function tile(id, u) {
    return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64"><defs>
      <linearGradient id="t_${u}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{{tileTop}}"/><stop offset="1" stop-color="{{tileBot}}"/></linearGradient>
      <linearGradient id="r_${u}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#FFFFFF" stop-opacity="0.55"/><stop offset="0.35" stop-color="#FFFFFF" stop-opacity="0.08"/><stop offset="1" stop-color="#000000" stop-opacity="0.16"/></linearGradient>
      <clipPath id="c_${u}"><path d="${TILE}"/></clipPath>
      <filter id="s_${u}" x="-12%" y="-12%" width="124%" height="128%"><feDropShadow dx="0" dy="1.2" stdDeviation="1.2" flood-color="#000000" flood-opacity="0.26"/></filter></defs>
      <path d="${TILE}" fill="url(#t_${u})" filter="url(#s_${u})"/><g clip-path="url(#c_${u})">${SYMBOLS[id]}<path d="${TILE}" fill="none" stroke="url(#r_${u})" stroke-width="1.8"/></g></svg>`;
  }
