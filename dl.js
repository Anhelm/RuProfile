const https = require("https");
const fs = require("fs");
const out = "C:/Users/markirovka/Documents/deepseek-harness/default-workspace/ruprofile/reference.jpg";
function get(u, r) {
  https.get(u, (res) => {
    if (res.statusCode >= 300 && res.statusCode < 400 && res.headers.location && r < 5) { res.resume(); return get(res.headers.location, r + 1); }
    if (res.statusCode !== 200) { console.error("HTTP " + res.statusCode); process.exit(1); }
    const chunks = [];
    res.on("data", (c) => chunks.push(c));
    res.on("end", () => { fs.writeFileSync(out, Buffer.concat(chunks)); console.log("OK " + Buffer.concat(chunks).length); });
  }).on("error", (e) => { console.error("ERR " + e.message); process.exit(1); });
}
get("https://media.forgecdn.net/attachments/1634/365/vanillainventory-jpg.jpg", 0);
