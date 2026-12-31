import { lstatSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { isUtf8 } from "node:buffer";

export function designBundle(dir) {
	const files = new Map();
	if (dir === undefined) return files;
	if (!dir || !lstatSync(dir).isDirectory()) throw Error("Expected a local design directory");
	const required = ["DESIGN.md","tokens.json","theme.css","variables.css"];
	for (const name of [...required,"owner.md","motion.md","roles.json"]) {
		const path = join(dir,name);
		const info = lstatSync(path,{ throwIfNoEntry:false });
		if (!info && !required.includes(name)) continue;
		if (!info?.isFile() || info.nlink !== 1 || info.size > 2000000) throw Error("Missing or unsafe design source "+name);
		const bytes = readFileSync(path);
		if (!isUtf8(bytes) || bytes.includes(0) || !bytes.toString().trim()) throw Error("Invalid design source "+name);
		files.set("design-system/sources/"+name,bytes.toString());
	}
	const object = name => {
		const value = JSON.parse(files.get("design-system/sources/"+name));
		if (!value || typeof value !== "object" || Array.isArray(value) || !Object.keys(value).length) throw Error("Expected object "+name);
		return value;
	};
	const tokens = object("tokens.json");
	if (files.has("design-system/sources/roles.json")) {
		let css = ":root {\n";
		for (const [role,key] of Object.entries(object("roles.json")).sort(([a],[b])=>a<b?-1:1)) {
			const color = tokens.color?.[key]?.$value;
			if (!["primary","primary-foreground","background","foreground","ring","card","border","accent"].includes(role) ||
				typeof key !== "string" || typeof color !== "string" || !/^#[0-9a-f]{6}$/i.test(color)) throw Error("Invalid mapped design color");
			css += "  --"+role+": "+color+";\n";
		}
		files.set("design-system/roles.css",css+"}\n");
	}
	return files;
}
