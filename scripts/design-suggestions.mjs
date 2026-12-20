// Only these editorial references can be selected for automatic download.
const references = {
	linear: [
		"Linear",
		"linear.app",
		"A single accent on a dark background. Dense rows are easy to scan with the keyboard.",
	],
	notion: [
		"Notion",
		"notion.com",
		"A light page with nested indentation. Expand details in place.",
	],
	stripe: [
		"Stripe",
		"stripe.com",
		"Prominent amounts with quiet explanations. Show terms before confirmation.",
	],
	airbnb: [
		"Airbnb",
		"airbnb.com",
		"Large photos, prices and short captions help people compare options.",
	],
	duolingo: [
		"Duolingo",
		"duolingo.com",
		"Short steps, a prominent action and visible progress after each step.",
	],
	spotify: [
		"Spotify",
		"spotify.com",
		"Covers stand out against a dark background. The current selection stays visible while scrolling.",
	],
	shopify: [
		"Shopify",
		"shopify.com",
		"A clear product grid and a high-contrast purchase button. Each option shows its price.",
	],
	vercel: [
		"Vercel",
		"vercel.com",
		"A monochrome grid emphasizes status, figures and technical details.",
	],
	headspace: [
		"Headspace",
		"headspace.com",
		"Warm colors and a single next step make a daily routine easy to follow.",
	],
	medium: [
		"Medium",
		"medium.com",
		"A narrow column and distinct headings support long reads.",
	],
	slack: [
		"Slack",
		"slack.com",
		"Color separates channels and groups. Participants and unread messages are easy to find.",
	],
	figma: [
		"Figma",
		"figma.com",
		"Neutral tools surround a colorful shared canvas.",
	],
	apple: [
		"Apple",
		"apple.com",
		"One object per screen, a large headline and few distractions.",
	],
	github: [
		"GitHub",
		"github.com",
		"Compact change lists show the author, status and next action.",
	],
	calm: [
		"Calm",
		"calm.com",
		"Cool tones, generous spacing and minimal controls during a session.",
	],
};

// Match the first task, not a brand. Each route includes an alternative composition.
const directions = [
	[
		[/landing|portfolio|presentation/i, /lending|portfolio|prezentats/],
		["apple", "figma", "stripe"],
		"Product introduction",
		"Show one useful outcome and invite readers to try it. Put details and terms after the main action.",
		"Place the example just below the button. Make the action available before the animation ends.",
	],
	[
		[/shop|e-?commerce|storefront|marketplace|online store|product catalog/i, /magazin|vitrin|tovar|marketplejs/],
		["shopify", "airbnb", "apple"],
		"Choosing a product",
		"Group each photo, name, price and stock level in a card. Put variant selection above Add to cart on the detail page.",
		"Keep price and purchase together. Put filters behind a button.",
	],
	[
		[/booking|travel|rental|hotel|tourism|ticket/i, /broni|\botel|puteshestv|arend|turizm|bilet/],
		["airbnb", "apple", "stripe"],
		"Search and booking",
		"Show dates and location above results. List the total price and terms before each Book button.",
		"Open filters separately. Retain dates when returning to results.",
	],
	[
		[/\bcrm\b|deal pipeline|sales (pipeline|funnel|team)|client database/i, /sdelk|voronk|baz[ay] klient|otdel prodazh/],
		["linear", "stripe", "notion"],
		"Managing deals",
		"Show deal stages and owners. Put the amount and next contact date beside each customer. Allow scheduling a call from the card.",
		"Use a list with a stage filter and show upcoming calls first.",
	],
	[
		[/financ|banking|payment|budget|invoice|expense|money/i, /finans|schet|byudzhet|platezh|rashod|bank|den'g/],
		["stripe", "vercel", "notion"],
		"Transaction overview",
		"Show the period and total first, then list transactions with dates and status. Right-align amounts and use tabular figures.",
		"Put the date below the transaction name and keep the amount on the right.",
	],
	[
		[/task|planner|to-?do|kanban|project tracker|calendar/i, /zad(ach|ani)|planirov|planer|treker proekt|kalendar|del na/],
		["linear", "notion", "duolingo"],
		"Managing tasks",
		"Place quick entry and Add task above the list. Each row needs a checkbox, title and due date. Return focus to the input after adding a task.",
		"Move the due date below the title. Keep the checkbox accessible.",
	],
	[
		[/school|learn|education|lesson|course|language/i, /obuch|urok|yazyk|kurs|obrazova|ucheb|shkol/],
		["duolingo", "headspace", "medium"],
		"Continuing a lesson",
		"Show the topic, completed steps and Continue lesson. Keep feedback next to the exercise after each answer.",
		"Stack answers in one column and show progress in text.",
	],
	[
		[/wellness|health|habit|fitness|meditation|workout|journal|sleep/i, /zdorov|fitnes|medita|trenirov|privych|dnevnik|son\b/],
		["headspace", "calm", "duolingo"],
		"Daily practice",
		"Show today's activity and duration above Start. After the session, show the result and offer another attempt.",
		"Keep controls within thumb reach and put history below.",
	],
	[
		[/music|movie|video|podcast|audio|film|media player/i, /muzyk|video|kino|fil'm|podkast|media|audio|pleer/],
		["spotify", "apple", "calm"],
		"Choosing and playing media",
		"Lead with unfinished media and Resume. Follow with collections, cover art and duration.",
		"Pin a compact player without obscuring the last list item.",
	],
	[
		[/reader|book|note|blog|wiki|library|article|knowledge base/i, /knig|chteni|chitat|chital|stat['e]|blog|zamet|tekst|baz[ay] znanij|bibliotek/],
		["medium", "notion", "apple"],
		"Reading and navigation",
		"Put the title and contents above the text. Limit lines to 65 characters, save reading position and support bookmarking by keyboard.",
		"Collapse the contents and keep text at least 18 px.",
	],
	[
		[/devtool|deploy|\bapi\b|git(hub)?\b|developer|repository|monitoring/i, /razrabot|programmist|repozit|deplo|monitoring/],
		["github", "vercel", "linear"],
		"Technical overview",
		"Show the resource and current status, then recent changes and a corrective action for failed entries. Use monospaced IDs.",
		"Wrap long IDs and move secondary columns into details.",
	],
	[
		[/chat|messag|team|collaboration/i, /chat|messendzh|soobscheni|komand|obscheni/],
		["slack", "notion", "figma"],
		"Team collaboration",
		"Separate channel navigation, discussion and reply input. Mark unread items with text and preserve drafts during navigation.",
		"Show a channel separately from the list. Restore focus to the selected channel.",
	],
	[
		[/design|canvas|editor|drawing|layout/i, /dizajn|redaktor|risovan|maket/],
		["figma", "notion", "linear"],
		"Editing",
		"Center the canvas. Place tool selection before it and show properties for the current object in an adjacent panel.",
		"Open properties from the bottom and keep Undo visible.",
	],
];
const fallback = [
	null,
	["notion", "linear", "apple"],
	"First action",
	"Name the outcome in the heading, show an example and offer the main action. Reveal other settings on request.",
	"Use a single column ordered by the steps of the task.",
];

export function referenceById(id) {
	if (!Object.hasOwn(references, id))
		throw new Error(
			"Unknown site ID. Run broccoli suggest to see available choices.",
		);
	const [name, domain, reason] = references[id];
	return {
		id,
		name,
		domain,
		reason,
		url: `https://www.shadcn.io/design/${id}`,
	};
}

// Keep legacy Russian briefs working alongside English prompts. Match romanized
// aliases separately so English words cannot trigger a partial alias match.
const letters = [
	"a", "b", "v", "g", "d", "e", "zh", "z", "i", "j", "k", "l", "m", "n", "o", "p",
	"r", "s", "t", "u", "f", "h", "ts", "ch", "sh", "sch", "", "y", "'", "e", "yu", "ya",
];
function matchDirection(brief) {
	const aliases = brief.toLowerCase()
		.replace(/[^\u0430-\u044f\u0451 ]/g, " ")
		.replace(/\u0451/g, "e")
		.replace(/[\u0430-\u044f]/g, (c) => letters[c.charCodeAt(0) - 0x430]);
	return directions.find(([[english, legacy]]) => english.test(brief) || legacy.test(aliases));
}

export function suggest(brief) {
	if (!brief.trim() || brief.length > 500 || /\p{Cc}/u.test(brief))
		throw new Error("Describe the product on one line using up to 500 characters.");
	const [, ids, scenario, layout, mobile] = matchDirection(brief) ?? fallback;
	return {
		brief: brief.trim(),
		scenario,
		layout,
		mobile,
		sites: ids.map(referenceById),
	};
}

export function showSuggestions({ scenario, sites }) {
	console.log(`\n${scenario}. Three directions for the first screen`);
	for (const [i, site] of sites.entries())
		console.log(
			`${i + 1}. ${site.name} (${site.id}) · https://${site.domain}\n   ${site.reason}\n   ${site.url}`,
		);
}
