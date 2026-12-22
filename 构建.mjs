import { execFileSync, spawnSync } from 'node:child_process'
import fs from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { build } from './打包.mjs'

const root = fileURLToPath(new URL('.',import.meta.url))
const native = process.platform === 'win32' ? 'storyworld.exe' : 'storyworld'

export function compile() {
  const env = {...process.env}
  const portable = env.LOCALAPPDATA && path.join(env.LOCALAPPDATA,'Codex','novel-rust')
  if (spawnSync('cargo',['--version']).error && portable && fs.existsSync(path.join(portable,'bin','cargo.exe'))) {
    const key = Object.keys(env).find(k=>k.toUpperCase()==='PATH') || 'PATH'
    env[key] = path.join(portable,'bin') + path.delimiter + (env[key] || '')
    env.RUSTC = path.join(portable,'bin','rustc.exe')
    env.CARGO_HOME = path.join(portable,'cargo')
    env.CARGO_TARGET_DIR = path.join(portable,'target')
  }
  const target = path.resolve(root,env.CARGO_TARGET_DIR || 'target')
  env.CARGO_TARGET_DIR = target
  const cargo = (...args) => execFileSync('cargo',args,{cwd:root,env,stdio:'inherit'})
  cargo('test','--offline','--locked')
  cargo('build','--offline','--locked','--release','--bin','storyworld')
  cargo('build','--offline','--locked','--release','--lib','--target','wasm32-unknown-unknown')
  const out = path.join(root,'发行')
  fs.mkdirSync(out,{recursive:true})
  fs.copyFileSync(path.join(target,'release',native),path.join(out,native))
  const wasm = 'storyworld_core.wasm'
  fs.copyFileSync(path.join(target,'wasm32-unknown-unknown','release',wasm),path.join(out,wasm))
}

if (process.argv[1] && path.resolve(process.argv[1])===fileURLToPath(import.meta.url)) {
  compile()
  build()
}
