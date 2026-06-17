/** JSON syntax highlighter for the API Playground response panel. */
export function syntaxHighlight(json: string): string {
  return json
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(
      /("(\\u[a-zA-Z0-9]{4}|\\[^u]|[^\\"])*"(\s*:)?|\b(true|false)\b|-?\d+(?:\.\d*)?(?:[eE][+-]?\d+)?|\bnull\b)/g,
      (match) => {
        let cls = "text-pink-400"; // number
        if (/^"/.test(match)) {
          cls = /:$/.test(match) ? "text-blue-400" : "text-green-400"; // key or string
        } else if (/true|false/.test(match)) {
          cls = "text-purple-400";
        } else if (/null/.test(match)) {
          cls = "text-stone-400";
        }
        return `<span class="${cls}">${match}</span>`;
      },
    );
}
