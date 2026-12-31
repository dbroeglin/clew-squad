// Unicode Mathematical Alphanumeric Symbols block starts: A, a, 0, Greek A.
const alphabets = new Map<string, readonly [number, number, number?, number?]>([
  ["bold", [0x1d400, 0x1d41a, 0x1d7ce, 0x1d6a8]],
  ["italic", [0x1d434, 0x1d44e, undefined, 0x1d6e2]],
  ["bold-italic", [0x1d468, 0x1d482, undefined, 0x1d71c]],
  ["script", [0x1d49c, 0x1d4b6]],
  ["bold-script", [0x1d4d0, 0x1d4ea]],
  ["fraktur", [0x1d504, 0x1d51e]],
  ["double-struck", [0x1d538, 0x1d552, 0x1d7d8]],
  ["bold-fraktur", [0x1d56c, 0x1d586]],
  ["sans-serif", [0x1d5a0, 0x1d5ba, 0x1d7e2]],
  ["bold-sans-serif", [0x1d5d4, 0x1d5ee, 0x1d7ec, 0x1d756]],
  ["sans-serif-italic", [0x1d608, 0x1d622]],
  ["sans-serif-bold-italic", [0x1d63c, 0x1d656, undefined, 0x1d790]],
  ["monospace", [0x1d670, 0x1d68a, 0x1d7f6]],
]);

// These glyphs were already assigned in Letterlike Symbols.
const exceptions = new Map([
  [0x1d455, 0x210e],
  [0x1d49d, 0x212c], [0x1d4a0, 0x2130], [0x1d4a1, 0x2131], [0x1d4a3, 0x210b],
  [0x1d4a4, 0x2110], [0x1d4a7, 0x2112], [0x1d4a8, 0x2133], [0x1d4ad, 0x211b],
  [0x1d4ba, 0x212f], [0x1d4bc, 0x210a], [0x1d4c4, 0x2134],
  [0x1d506, 0x212d], [0x1d50b, 0x210c], [0x1d50c, 0x2111], [0x1d515, 0x211c], [0x1d51d, 0x2128],
  [0x1d53a, 0x2102], [0x1d53f, 0x210d], [0x1d545, 0x2115], [0x1d547, 0x2119],
  [0x1d548, 0x211a], [0x1d549, 0x211d], [0x1d551, 0x2124],
]);
const greekSymbols = "\u03f4\u2207\u2202\u03f5\u03d1\u03f0\u03d5\u03f1\u03d6";

export function mathVariantText(value: string, variant: string): string | undefined {
  const alphabet = alphabets.get(variant);
  if (!alphabet) return;
  const [upper, lower, digit, greek] = alphabet;
  return [...value].map((character) => {
    const code = character.codePointAt(0) ?? 0;
    let styled: number | undefined;
    if (code >= 65 && code <= 90) styled = upper + code - 65;
    else if (code >= 97 && code <= 122) styled = lower + code - 97;
    else if (digit && code >= 48 && code <= 57) styled = digit + code - 48;
    else if (greek && code >= 0x391 && code <= 0x3a9) styled = greek + code - 0x391;
    else if (greek && code >= 0x3b1 && code <= 0x3c9) styled = greek + 26 + code - 0x3b1;
    else if (greek) {
      const symbol = greekSymbols.indexOf(character);
      if (symbol >= 0) styled = greek + (symbol === 0 ? 17 : symbol === 1 ? 25 : 49 + symbol);
    }
    return styled === undefined ? character : String.fromCodePoint(exceptions.get(styled) ?? styled);
  }).join("");
}
