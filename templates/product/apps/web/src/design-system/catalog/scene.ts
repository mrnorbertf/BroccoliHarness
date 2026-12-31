export const titleLimit = 80;

export function sceneTitle(value: string) {
	const title = value.trim();
	return title && title.length <= titleLimit ? title : null;
}
