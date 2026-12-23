// The landing page and install guide (designed in Claude Design): the pages plus their pictures and font.
import landing from "./index.html";
import install from "./install.html";
import midnite from "./midnite.html";
import lamp from "./lamp.html";
import pdfdll from "./pdfdll.html";
import pdfzip from "./pdf-preview.zip";
import l0 from "./mask-lamp.png";
import l1 from "./lamp-icon.png";
import m0 from "./mask-m.png";
import m1 from "./mask-couch.png";
import m2 from "./mask-moon.png";
import m3 from "./og-midnite.png";
import m4 from "./mask-discord.png";
import m5 from "./ic-couch.png";
import m6 from "./og-rain.gif";
import a0 from "./amb-body.png";
import a1 from "./amb-cal.png";
import a2 from "./amb-scrubs.png";
import a3 from "./amb-smart.png";
import a4 from "./amb-upnext.png";
import a5 from "./av-lx0nit.jpg";
import a6 from "./av-mari.jpg";
import a7 from "./av-north.jpg";
import a8 from "./av-xnite.jpg";
import a9 from "./couch-boil.webp";
import a10 from "./grain.png";
import a11 from "./hero-body.jpg";
import a12 from "./hero-scrubs.jpg";
import a13 from "./logo-body.png";
import a14 from "./logo-scrubs.png";
import a15 from "./satoshi.woff2";
import a16 from "./scr-cal.jpg";
import a17 from "./scr-couch.jpg";
import a18 from "./scr-lists.jpg";
import a19 from "./scr-pip.jpg";
import a20 from "./scr-smart.jpg";
import a21 from "./scr-upnext.jpg";
import a22 from "./th-a.jpg";
import a23 from "./th-b.jpg";
import a24 from "./th-c.jpg";

export const LANDING_HTML: string = landing;
export const INSTALL_PAGE: string = install;
/** midnite.club itself: the club (couch has its own page at /couch) */
export const MIDNITE_PAGE: string = midnite;
export const LAMP_PAGE: string = lamp;
/** /pdfdll: the PDF previewer, up for review (not linked from anywhere) */
export const PDFDLL_PAGE: string = pdfdll;
export const PDFDLL_ZIP: ArrayBuffer = pdfzip;
export const LANDING_FILES: Record<string, [ArrayBuffer, string]> = {
  "mask-m.png": [m0, "image/png"],
  "mask-lamp.png": [l0, "image/png"],
  "lamp-icon.png": [l1, "image/png"],
  "mask-couch.png": [m1, "image/png"],
  "mask-moon.png": [m2, "image/png"],
  "og-midnite.png": [m3, "image/png"],
  "mask-discord.png": [m4, "image/png"],
  "ic-couch.png": [m5, "image/png"],
  "og-rain.gif": [m6, "image/gif"],
  "amb-body.png": [a0, "image/png"],
  "amb-cal.png": [a1, "image/png"],
  "amb-scrubs.png": [a2, "image/png"],
  "amb-smart.png": [a3, "image/png"],
  "amb-upnext.png": [a4, "image/png"],
  "av-lx0nit.jpg": [a5, "image/jpeg"],
  "av-mari.jpg": [a6, "image/jpeg"],
  "av-north.jpg": [a7, "image/jpeg"],
  "av-xnite.jpg": [a8, "image/jpeg"],
  "couch-boil.webp": [a9, "image/webp"],
  "grain.png": [a10, "image/png"],
  "hero-body.jpg": [a11, "image/jpeg"],
  "hero-scrubs.jpg": [a12, "image/jpeg"],
  "logo-body.png": [a13, "image/png"],
  "logo-scrubs.png": [a14, "image/png"],
  "satoshi.woff2": [a15, "font/woff2"],
  "scr-cal.jpg": [a16, "image/jpeg"],
  "scr-couch.jpg": [a17, "image/jpeg"],
  "scr-lists.jpg": [a18, "image/jpeg"],
  "scr-pip.jpg": [a19, "image/jpeg"],
  "scr-smart.jpg": [a20, "image/jpeg"],
  "scr-upnext.jpg": [a21, "image/jpeg"],
  "th-a.jpg": [a22, "image/jpeg"],
  "th-b.jpg": [a23, "image/jpeg"],
  "th-c.jpg": [a24, "image/jpeg"],
};
