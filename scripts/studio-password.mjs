import { readFileSync } from "node:fs";
import { passwordRecord } from "../studio-password.mjs";

if (process.stdin.isTTY || process.stdout.isTTY)
  throw new Error(
    "Pipe a password file into this command and send its output to the secret store.",
  );
const password = readFileSync(0, "utf8").replace(/\r?\n$/, "");
process.stdout.write(await passwordRecord(password));
