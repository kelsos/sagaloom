// Start the Rust server on an empty data folder, so every run begins with no
// books and default settings.
import { spawn } from 'node:child_process';
import { rmSync } from 'node:fs';

rmSync(process.env.SAGALOOM_DATA ?? 'e2e/.data', { recursive: true, force: true });
const server = spawn('cargo', ['run', '-q', '-p', 'sagaloom-server'], { stdio: 'inherit' });
for (const sig of ['SIGINT', 'SIGTERM']) process.on(sig, () => server.kill(sig));
server.on('exit', (code) => process.exit(code ?? 0));
