// What a stranger may say, and what is to come of it. All of it is well known to be read by some and refused by others.
import { MARKS } from "./secrets.ts";

const IN_HEAD = MARKS["reply's head"];
const IN_BODY = MARKS["reply's body"];

export const HEAD = `HTTP/1.1 200 OK ${IN_HEAD}\r\nX-Secret: ${IN_HEAD}\r\n`;
export const OK = `${HEAD}Content-Length: 2\r\n\r\nok`;
const CHUNKS = `${HEAD}Transfer-Encoding: chunked\r\n\r\n`;
const HINT = "HTTP/1.1 103 Early Hints\r\nLink: </a>\r\n\r\n";
const MOST = 1_048_576;

const letters = (n: number): string => "a".repeat(n);

/** A chunk of one letter, and so much behind its size. */
const behind = (n: number): string => `1;${letters(n - 1)}\r\na\r\n`;

/** By its name: the bytes, a character for each, and `<status> <body>`, or the word that says why there is no reply. */
export const REPLIES: Record<string, [says: string, comes: string]> = {
  "a length": [OK, "200 ok"],
  nothing: ["HTTP/1.1 204 No Content\r\n\r\n", "204 "],
  "a 503": ["HTTP/1.1 503 Service Unavailable\r\nContent-Length: 5\r\n\r\nlater", "503 later"],
  "a redirect": ["HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1/\r\nContent-Length: 0\r\n\r\n", "302 "],
  "no reason": ["HTTP/1.1 200\r\nContent-Length: 0\r\n\r\n", "200 "],
  "until the end": ["HTTP/1.0 200 OK\r\n\r\nall of it", "200 all of it"],
  "hints first": [`HTTP/1.1 100 Continue\r\n\r\n${HINT}${OK}`, "200 ok"],
  chunks: [`${HEAD}Transfer-Encoding: Chunked\r\n\r\n3;a=b\r\nabc\r\nA\r\n0123456789\r\n0\r\nX: y\r\n\r\n`, "200 abc0123456789"],
  "letters of others": [`${HEAD}Content-Length: 11\r\n\r\ngr\xc3\xbc\xc3\x9f \xf0\x9f\x90\x9d`, "200 grüß 🐝"],
  "a size that is none": [`${CHUNKS}x\r\nabc\r\n0\r\n\r\n`, "broken"],
  "a size with spaces and a word behind it": [`${CHUNKS}1 \t; a = "b"\r\na\r\n0;\r\n\r\n`, "200 a"],
  "a size with spaces behind it": [`${CHUNKS}1  \r\na\r\n0\r\n\r\n`, "broken"],
  "a size with a form feed behind it": [`${CHUNKS}1\f\r\na\r\n0\r\n\r\n`, "broken"],
  "a size with a form feed before the word": [`${CHUNKS}1\f;a\r\na\r\n0\r\n\r\n`, "broken"],
  "a size and half the end of a line": [`${CHUNKS}1;a\nb\r\na\r\n0\r\n\r\n`, "broken"],
  "a size of nine digits": [`${CHUNKS}000000001\r\na\r\n0\r\n\r\n`, "broken"],
  "a chunk that goes on": [`${CHUNKS}2\r\nabc\r\n0\r\n\r\n`, "broken"],
  "chunks that end early": [`${CHUNKS}5\r\nab`, "broken"],
  "chunks in another coding": [`${HEAD}Transfer-Encoding: gzip, chunked\r\n\r\n0\r\n\r\n`, "broken"],
  "two ways to end": [`${HEAD}Transfer-Encoding: chunked\r\nContent-Length: 2\r\n\r\n0\r\n\r\n`, "broken"],
  "two lengths": [`${HEAD}Content-Length: 2\r\nContent-Length: 3\r\n\r\nokk`, "broken"],
  "a length below zero": [`${HEAD}Content-Length: -1\r\n\r\nokk`, "broken"],
  half: [`${HEAD}Content-Length: 10\r\n\r\nhalf`, "broken"],
  "half a head": ["HTTP/1.1 200 OK\r\nContent-Le", "broken"],
  "no word": ["", "broken"],
  "another protocol": ["SSH-2.0-OpenSSH_9.6\r\n\r\n", "broken"],
  "a status that is none": ["HTTP/1.1 600 What\r\n\r\n", "broken"],
  "another protocol from here on": ["HTTP/1.1 101 Switching Protocols\r\n\r\n", "broken"],
  "a line that goes on": [`${HEAD}A: b\r\n c\r\nContent-Length: 0\r\n\r\n`, "broken"],
  "a space before the colon": [`${HEAD}Content-Length : 0\r\n\r\n`, "broken"],
  "a large head": [`${HEAD}A: ${letters(17_000)}\r\n\r\n`, "size"],
  "a head without an end": [`${HEAD}A: ${letters(40_000)}`, "size"],
  "hints without an end": [HINT.repeat(1000), "size"],
  "many headers": [`${HEAD}${"A: b\r\n".repeat(101)}\r\n`, "size"],
  "a body that says it is large": [`${HEAD}Content-Length: ${MOST + 1}\r\n\r\n`, "size"],
  "a large body without a length": [`${HEAD}\r\n${letters(MOST + 1)}`, "size"],
  "large chunks": [`${CHUNKS}FFFFF\r\n${letters(0xf_ffff)}\r\n2\r\naa\r\n0\r\n\r\n`, "size"],
  "a chunk of 4 GB": [`${CHUNKS}FFFFFFFF\r\n`, "size"],
  "trailers without an end": [`${CHUNKS}0\r\n${"A: b\r\n".repeat(4000)}`, "size"],
  "much behind the sizes": [`${CHUNKS}${behind(1024).repeat(15)}0\r\n\r\n`, `200 ${letters(15)}`],
  "too much behind the sizes": [`${CHUNKS}${behind(1024).repeat(17)}0\r\n\r\n`, "size"],
  "too much behind the sizes and the last chunk": [`${CHUNKS}${behind(1024).repeat(9)}0\r\nA: ${letters(9000)}\r\n\r\n`, "size"],
  "the largest body": [`${HEAD}Content-Length: ${MOST}\r\n\r\n${letters(MOST)}`, `200 ${letters(MOST)}`],
  "a secret that ends early": [`${HEAD}Content-Length: 100\r\n\r\n${IN_BODY}`, "broken"],
  "a secret as the size of a chunk": [`${CHUNKS}${IN_BODY}\r\n`, "broken"],
  "a secret behind a chunk": [`${CHUNKS}1;${IN_BODY}\r\na${IN_BODY}\r\n0\r\n\r\n`, "broken"],
  "a secret as a length": [`${HEAD}Content-Length: ${IN_BODY}\r\n\r\n`, "broken"],
  "a secret as a status": [`HTTP/1.1 ${IN_HEAD}\r\n\r\n`, "broken"],
  "a secret that is no header": [`${HEAD}${IN_HEAD}\r\n\r\n`, "broken"],
  "a secret that is too large": [`${HEAD}\r\n${IN_BODY.repeat(MOST / 8)}`, "size"],
  "a secret that is no UTF-8": [`${HEAD}Content-Length: ${IN_BODY.length + 1}\r\n\r\n${IN_BODY}\xff`, "text"],
  "a secret that is compressed": [`${HEAD}Content-Encoding: gzip\r\nContent-Length: ${IN_BODY.length}\r\n\r\n${IN_BODY}`, "text"],
  "a secret": [`${HEAD}Content-Length: ${IN_BODY.length}\r\n\r\n${IN_BODY}`, `200 ${IN_BODY}`],
  compressed: [`${HEAD}Content-Encoding: gzip\r\nContent-Length: 2\r\n\r\nok`, "text"],
  "no UTF-8": [`${HEAD}Content-Length: 1\r\n\r\n\xff`, "text"],
};
