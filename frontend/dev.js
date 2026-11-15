/**
 * Start the Vite dev server with the port of the Rust api-server it proxies to: `--api-port <port>` (or
 * `--api-port=<port>`), which Vite itself refuses as an unknown option, becomes the API_PORT environment variable
 * read by vite.config.ts. The other arguments go to Vite, e.g. `--port <port>` for its own port.
 */
import { spawn } from 'node:child_process';

const viteArguments = [];
const givenArguments = process.argv.slice(2);
for (let index = 0; index < givenArguments.length; index++) {
    const argument = givenArguments[index];
    if (argument === '--api-port') {
        process.env.API_PORT = givenArguments[++index];
    } else if (argument.startsWith('--api-port=')) {
        process.env.API_PORT = argument.slice('--api-port='.length);
    } else {
        viteArguments.push(argument);
    }
}
if ('API_PORT' in process.env && !/^\d+$/.test(process.env.API_PORT ?? '')) {
    console.error(`Invalid api-server port: ${process.env.API_PORT}`);
    process.exit(1);
}
spawn('vite', viteArguments, { stdio: 'inherit' }).on('exit', (code) => process.exit(code ?? 1));
