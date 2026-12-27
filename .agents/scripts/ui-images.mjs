import { createHash } from "node:crypto";
import { writeFileSync, lstatSync, readFileSync, realpathSync } from "node:fs";
import { resolve } from "node:path";
import { crc32, inflateSync, deflateSync } from "node:zlib";
import { ensure } from "./tasks.mjs";

// Browser screenshots at CSS scale, 8-bit RGB or RGBA. Bound decoding and
// reject corrupt or truncated files before retaining any evidence.
export function screenshot(file, narrow, since = 0, decode = false) {
	const stat = lstatSync(file, { throwIfNoEntry: false });
	ensure(stat?.isFile() && realpathSync(file) === resolve(file) && stat.size <= 16 * 1024 ** 2,
		"Missing or unsafe UI screenshot " + file);
	ensure(Math.ceil(stat.mtimeMs) >= since, "Recapture stale UI screenshot " + file);
	const bytes = readFileSync(file);
	const invalid = "Invalid browser PNG " + file;
	ensure(bytes.length >= 57 && bytes.toString("hex", 0, 16) === "89504e470d0a1a0a0000000d49484452", invalid);
	const width = bytes.readUInt32BE(16);
	const height = bytes.readUInt32BE(20);
	ensure((narrow ? width >= 280 && width <= 768 : width >= 1024) && height >= 240,
		"Wrong viewport for " + file);
	ensure(bytes[24] === 8 && [2,6].includes(bytes[25]) && bytes[28] === 0, invalid);
	const size = (width * (bytes[25] === 2 ? 3 : 4) + 1) * height;
	ensure(size <= 64 * 1024 ** 2, invalid);
	const chunks = [];
	let end = false;
	for (let i = 8; i + 12 <= bytes.length;) {
		const next = i + bytes.readUInt32BE(i) + 12;
		ensure(next <= bytes.length && crc32(bytes.subarray(i+4, next-4)) === bytes.readUInt32BE(next-4), invalid);
		const type = bytes.toString("latin1", i+4, i+8);
		if (type === "IDAT") chunks.push(bytes.subarray(i+8, next-4));
		if (type === "IEND") { end = next === bytes.length; break; }
		i = next;
	}
	ensure(end && chunks.length, invalid);
	const rows = inflateSync(Buffer.concat(chunks), { maxOutputLength: size });
	ensure(rows.length === size, invalid);
	const channels = bytes[25] === 2 ? 3 : 4;
	const stride = size / height;
	let varied = false;
	for (let row = 0; row < size; row += stride) {
		const filter = rows[row];
		ensure(filter <= 4, invalid);
		for (let x = 1; x < stride; x++) {
			const i = row+x;
			const a = x > channels ? rows[i-channels] : 0;
			const b = row ? rows[i-stride] : 0;
			const c = row && x > channels ? rows[i-stride-channels] : 0;
			if (filter === 1) rows[i] += a;
			if (filter === 2) rows[i] += b;
			if (filter === 3) rows[i] += (a+b)>>1;
			if (filter === 4) {
				const pa = Math.abs(b-c), pb = Math.abs(a-c), pc = Math.abs(a+b-2*c);
				rows[i] += pa <= pb && pa <= pc ? a : pb <= pc ? b : c;
			}
			if (x > channels && rows[i] !== a) varied = true;
		}
	}
	ensure(varied, "Blank UI screenshot " + file);
	const shot = { file, width, height, sha256: createHash("sha256").update(bytes).digest("hex") };
	if (decode) shot.rgb = (x,y) => rows.readUIntBE(stride*y+1+x*channels,3);
	return shot;
}

function uint(n) {
	const bytes = Buffer.alloc(4);
	bytes.writeUInt32BE(n);
	return bytes;
}
function chunk(type, data) {
	const body = Buffer.concat([Buffer.from(type), data]);
	return Buffer.concat([uint(data.length), body, uint(crc32(body))]);
}

function render(file, width, height, pixel) {
	const header = Buffer.concat([uint(width), uint(height), Buffer.from([8,2,0,0,0])]);
	const pixels = Buffer.alloc((width*3+1)*height);
	for (let y=0;y<height;y++) for (let x=0;x<width;x++)
		pixels.writeUIntBE(pixel(x,y), y*(width*3+1)+1+x*3,3);
	writeFileSync(file, Buffer.concat([
		Buffer.from("89504e470d0a1a0a","hex"), chunk("IHDR", header),
		chunk("IDAT", deflateSync(pixels)), chunk("IEND", Buffer.alloc(0)),
	]), {flag:"wx",mode:0o600});
}

// Compare local decoded pixels. A browser isn't needed to inspect captures.
export function compare(current, approved, prefix) {
	const {width, height} = current;
	const resized = approved && (width !== approved.width || height !== approved.height);
	const differs = (x,y) => resized || current.rgb(x,y) !== approved.rgb(x,y);
	let count = 0, left = width, top = height, right = 0, bottom = 0;
	if (approved) for (let y=0;y<height;y++) for (let x=0;x<width;x++) {
		if (!differs(x,y)) continue;
		count++;
		left = Math.min(left,x); top = Math.min(top,y);
		right = Math.max(right,x); bottom = Math.max(bottom,y);
	}
	const scale = Math.max(1, Math.ceil(width/480));
	render(prefix+"-overview.png",Math.floor(width/scale),Math.floor(height/scale),(x,y) => {
		const dx = x*scale, dy = y*scale;
		return count && (dx>=left && dx<=right && (Math.abs(dy-top)<scale || Math.abs(dy-bottom)<scale) ||
			dy>=top && dy<=bottom && (Math.abs(dx-left)<scale || Math.abs(dx-right)<scale)) ? 0xf00066 : current.rgb(dx,dy);
	});
	if (!approved) return {status:"unbaselined"};
	if (!count) return {status:"identical",baseline:approved.sha256};
	left = Math.max(0,left-12); top = Math.max(0,top-12);
	right = Math.min(width-1,right+12); bottom = Math.min(height-1,bottom+12);
	render(prefix+"-detail.png", right-left+1,bottom-top+1,(x,y) => current.rgb(left+x,top+y));
	return {status:resized?"resized":"changed",baseline:approved.sha256,count,left,top,right,bottom};
}
