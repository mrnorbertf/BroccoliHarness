import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { crc32, deflateSync } from "node:zlib";
import { createHash } from "node:crypto";
import { parse } from "yaml";
import { digest } from "../.agents/scripts/ui-review.mjs";

const surface = {
	id:"tasks",direction:"One aligned column of task titles",rationale:"Dense rows expose more saved tasks",
	journey:"Retry keeps the title in the field",mechanism:"Saving adds one title to the list",guide:"DESIGN.md form hierarchy",tokens:"leaf and paper contrast",
	component:"RadioGroup selection states",accessibility:"Arrow keys move visible focus",
	states:["initial","failure","success"],persistence:true,
};
export const design = JSON.stringify({surfaces:[surface]});
export const observations = {
	reviewer:"Fixture QA",verdict:"pass",
	surfaces:[{id:"tasks", webAudit:"Task form survives a failed response",accessibilityAudit:"Tab shows Save button focus",mechanismResult:"Saved item remained visible after reload", narrow:"Labels wrap above the input", wide:"Form and preview align",
		readability:"Labels visible", contrast:"Dark text on paper",grid:"Fields align",focus:"Ring follows input",
		action:"Type a title and press Enter",expected:"One saved title",actual:"One title remained after reload",
		keyboard:"Tab reached the field",recovery:"Offline retry saved once",motion:"Reduced motion skipped fade",
		reviewed:"0".repeat(64)}],
};
function uint(n) {
	const bytes = Buffer.alloc(4);
	bytes.writeUInt32BE(n);
	return bytes;
}
function chunk(type, data) {
	const body = Buffer.concat([Buffer.from(type), data]);
	return Buffer.concat([uint(data.length), body, uint(crc32(body))]);
}
export function review(cwd, id) {
	const dir = join(cwd, ".work/ui-review", id);
	mkdirSync(dir, { recursive: true });
	const local = join(cwd,".work",id+".yaml");
	const checkpoint = parse(readFileSync(existsSync(local)?local:join(cwd,"../..",id+".yaml"),"utf8"));
	const record = {browser:"Fixture Chromium",url:"http://localhost",path:"/",change:id,revision:checkpoint.revision,design:digest(surface)};
	for (const [name, width] of [["narrow", 390], ["wide", 1280]]) {
		const header = Buffer.concat([uint(width), uint(480), Buffer.from([8,2,0,0,0])]);
		record[name] = [...surface.states,"reopened"].map((state,i)=>{
			const pixels = Buffer.alloc((width*3+1)*480);
			pixels.fill(200, 64, 256+i*10);
			const bytes = Buffer.concat([
				Buffer.from("89504e470d0a1a0a","hex"), chunk("IHDR", header),
				chunk("IDAT", deflateSync(pixels)), chunk("IEND", Buffer.alloc(0)),
			]);
			writeFileSync(join(dir,"tasks-"+state+"-"+name+".png"),bytes);
			const actual = ["Ready","Failed","Saved","Saved"][i];
			return {state,steps:[i===3?{reload:true}:{press:"Enter"}],selector:"div",actual,expected:actual,
				focused:true,focusSnapshot:'- button "Save"',overflow:false,sha256:createHash("sha256").update(bytes).digest("hex")};
		});
	}
	writeFileSync(join(dir,"tasks.json"),JSON.stringify(record));
	return JSON.stringify({...observations,surfaces:[{...observations.surfaces[0],reviewed:digest(record)}]});
}
