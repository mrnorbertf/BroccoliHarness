import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { spawnSync } from "node:child_process";
import { expect, test } from "vitest";

test("[skill-design-delivery] Design boundaries", () => {
	const root = mkdtempSync(join(tmpdir(), "boundary-"));
	try {
		const put = (path, value) => writeFileSync(join(root,path),value);
		const check = () => spawnSync(process.execPath,[resolve("design-boundaries.mjs")], {cwd:root,encoding:"utf8"});
		for (const dir of ["src/new","src/legacy","src/design-system"]) mkdirSync(join(root,dir),{recursive:true});
		put("design-boundaries.json", JSON.stringify({roots:["src/new","src/design-system"], exceptions:{"src/new/exception.tsx":"Owner exception for native picker"}}));
		for (const path of ["src/new/exception.tsx","src/legacy/form.tsx","src/design-system/private.tsx"])
			put(path, "export default <input />;");
		put("src/new/scene.tsx", 'import {Button} from "@/design-system"; export default <Button />;');
		expect(check().status).toBe(0);
		put("src/new/scene.tsx", 'import {Button} from "../design-system/private";\nexport * from "@/components/ui/button";\nimport("@base-ui/react");\nconst field = <button style={{color:"#112233"}} />;');
		const result = check();
		expect(result.status).toBe(1);
		for (const line of [1,2,3,4]) expect(result.stderr).toContain("scene.tsx:"+line+" ");
		expect(result.stderr).toContain("semantic color");
		expect(result.stderr).toContain("Reuse a system control");
	} finally { rmSync(root,{recursive:true,force:true}); }
});
