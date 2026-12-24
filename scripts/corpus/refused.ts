/** Two landings that each take their own side out of a program's `refused` leave a file that refuses nothing. */
export const WITHOUT_EMPTY_REFUSED = "find src/corpus libs -name refused ! -exec grep -q '^[a-z]' {} ';' -delete";
