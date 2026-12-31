// Run from the web package. Existing products may enroll one feature at a time.
import { readFileSync, readdirSync, lstatSync } from "node:fs";
import { normalize, dirname, join, sep } from "node:path";
import ts from "typescript";

const {roots, exceptions} = JSON.parse(readFileSync("design-boundaries.json","utf8"));
const safe = file => typeof file === "string" && /^src(?:\/[^/]+)*$/.test(file) &&
  file.split("/").every(part => part !== "." && part !== ".." && !part.includes("\\"));
if (!Array.isArray(roots) || !roots.length || !roots.every(safe)) throw Error("Select migrated roots inside src");
for (const [path, why] of Object.entries(exceptions)) {
  if (!safe(path) || !lstatSync(path).isFile() || typeof why !== "string" || why.trim().length < 12)
    throw Error("Explain each exact file exception: "+path);
}
const privatePath = (file, spec) => {
  const path = normalize(spec.startsWith("@/") ? "src/"+spec.slice(2) :
    spec.startsWith(".") ? join(dirname(file),spec) : spec).split(sep).join("/").split(/[?#]/)[0];
  return /^(?:@base-ui\/|@radix-ui\/|src\/components\/ui(?:\/|$)|src\/design-system\/)/.test(path);
};
function inspect(file) {
  const stat = lstatSync(file);
  if (stat.isSymbolicLink()) throw Error("Unexpected link "+file);
  if (stat.isDirectory()) {
    for (const child of readdirSync(file)) inspect(file+"/"+child);
    return;
  }
  if (/^src\/(?:design-system|components\/ui)\//.test(file) || Object.hasOwn(exceptions,file)) return;
  if (!/\.(?:[jt]sx?|css)$/.test(file) || /\.(?:spec|test)\.[jt]sx?$/.test(file)) return;
  const text = readFileSync(file,"utf8");
  const report = (pos, issue) => {
    console.error(file+":"+text.slice(0,pos).split("\n").length+" "+issue);
    process.exitCode=1;
  };
  if (file !== "src/style.css") {
    for (const match of text.matchAll(/#[\da-f]{3,8}\b|\b(?:rgba?|hsla?|oklch)\(/gi))
      report(match.index,"Use a semantic color");
  }
  if (file.endsWith(".css")) return;
  const source = ts.createSourceFile(file,text,ts.ScriptTarget.Latest,true);
  function visit(node) {
    const spec = ts.isImportDeclaration(node)||ts.isExportDeclaration(node) ? node.moduleSpecifier :
      ts.isCallExpression(node) && ["import","require"].includes(node.expression.getText(source)) ? node.arguments[0] : null;
    if (spec && ts.isStringLiteralLike(spec) && privatePath(file,spec.text))
      report(spec.getStart(source),"Use the public design-system entry");
    if ((ts.isJsxOpeningElement(node)||ts.isJsxSelfClosingElement(node)) &&
        /^(button|select|input|textarea|dialog)$/.test(node.tagName.getText(source)))
      report(node.getStart(source),"Reuse a system control");
    ts.forEachChild(node,visit);
  }
  visit(source);
}
for (const root of roots) inspect(root);
