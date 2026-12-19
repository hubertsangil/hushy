// Copies what the website shares with the app into site/public: the UI sounds, the favicons and the
// social preview. Run by `npm run site:dev` and `npm run site:build`.
import { cpSync, mkdirSync } from "node:fs";

const root = new URL("../", import.meta.url);
const to = (path) => new URL(`site/public/${path}`, root);
mkdirSync(to(""), { recursive: true });
cpSync(new URL("ui/public/sounds", root), to("sounds"), { recursive: true });
for (const file of ["favicon.svg", "favicon.ico", "apple-touch-icon.png"]) cpSync(new URL(`brand/kit/web/${file}`, root), to(file));
cpSync(new URL("docs/media/social-preview.png", root), to("social-preview.png"));
cpSync(new URL("docs/media/app-simple.png", root), to("app-simple.png"));
