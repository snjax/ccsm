export function highlight(text: string, needle: string): { text: string; marked: boolean }[] {
  if (!needle) return [{ text, marked: false }];

  const lc = text.toLowerCase();
  const n = needle.toLowerCase();
  const parts: { text: string; marked: boolean }[] = [];
  let idx = 0;

  while (idx < text.length) {
    const found = lc.indexOf(n, idx);

    if (found < 0) {
      parts.push({ text: text.slice(idx), marked: false });
      break;
    }

    if (found > idx) {
      parts.push({ text: text.slice(idx, found), marked: false });
    }

    parts.push({ text: text.slice(found, found + needle.length), marked: true });
    idx = found + needle.length;
  }

  return parts;
}
