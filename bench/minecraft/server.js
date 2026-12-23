const fs = require('fs')
const path = require('path')
const { spawn } = require('child_process')
const { sleep, withTimeout } = require('./lib')

class Server {
  constructor (cmd, args, dir) {
    this.cmd = cmd
    this.args = args
    this.dir = dir
    this.lines = []
    this.waiters = []
    this.proc = null
  }

  start (timeoutMs) {
    fs.mkdirSync(this.dir, { recursive: true })
    this.proc = spawn(this.cmd, this.args, { cwd: this.dir, stdio: ['pipe', 'pipe', 'pipe'], env: process.env })
    this.pid = this.proc.pid
    const log = fs.createWriteStream(path.join(this.dir, 'console.log'), { flags: 'a' })
    const onData = buf => {
      log.write(buf)
      for (const raw of buf.toString().split('\n')) {
        const line = raw.trimEnd()
        if (!line) continue
        this.lines.push(line)
        if (this.lines.length > 5000) this.lines.splice(0, 1000)
        for (const w of this.waiters.slice()) {
          if (w.re.test(line)) {
            this.waiters.splice(this.waiters.indexOf(w), 1)
            w.resolve(line)
          }
        }
      }
    }
    this.proc.stdout.on('data', onData)
    this.proc.stderr.on('data', onData)
    this.exited = new Promise(resolve => this.proc.on('exit', code => resolve(code)))
    const ready = new Promise(resolve => this.waiters.push({ re: /Done \(/, resolve }))
    return withTimeout(ready, timeoutMs, 'server start')
  }

  console (cmd) {
    this.proc.stdin.write(cmd + '\n')
  }

  async stop () {
    if (!this.proc || this.proc.exitCode !== null) return
    this.console('stop')
    const code = await Promise.race([this.exited, sleep(30000).then(() => 'timeout')])
    if (code === 'timeout') {
      try { process.kill(this.pid, 'SIGTERM') } catch (e) {}
      await Promise.race([this.exited, sleep(5000)])
      try { process.kill(this.pid, 'SIGKILL') } catch (e) {}
    }
  }
}

function vanilla (jar, dir, o) {
  if (process.env.EULA !== 'true') throw new Error('set EULA=true to run the Minecraft server')
  fs.mkdirSync(dir, { recursive: true })
  fs.writeFileSync(path.join(dir, 'eula.txt'), 'eula=true\n')
  const props = {
    'online-mode': false,
    'server-ip': '127.0.0.1',
    'server-port': o.port,
    'level-seed': o.seed,
    'level-type': 'minecraft\\:flat',
    gamemode: 'creative',
    'force-gamemode': true,
    difficulty: 'peaceful',
    'view-distance': 6,
    'simulation-distance': 6,
    'spawn-protection': 0,
    'max-players': 8,
    'network-compression-threshold': -1,
    'pause-when-empty-seconds': -1,
    'sync-chunk-writes': false
  }
  fs.writeFileSync(path.join(dir, 'server.properties'), Object.entries(props).map(([k, v]) => `${k}=${v}`).join('\n') + '\n')
  return new Server(o.java, ['-Xms4G', '-Xmx4G', '-jar', path.resolve(jar), 'nogui'], dir)
}

module.exports = { Server, vanilla }
