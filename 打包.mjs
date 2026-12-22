import fs from 'node:fs'
import { fileURLToPath } from 'node:url'
import path from 'node:path'
import { createWorld } from './界面/运行.mjs'

const file = name => new URL(name,import.meta.url)
const read = name => fs.readFileSync(file(name),'utf8')
export function build(additional = []) {
  const books = [read('示例/潮钟.md'), read('示例/雾港.md'), read('示例/远星站.world'), read('示例/渡口.world'), read('示例/停战.md'), ...additional]
  const bytes = fs.readFileSync(file('发行/storyworld_core.wasm'))
  const simulate = createWorld(bytes)
  for (const src of books) {
    const result = simulate(src)
    if (result.issues.length) throw Error(result.issues.join('\n'))
    console.log(result.title, result.events.length, '条记录', result.links, '条因果边')
  }
  const html = read('界面/页面.html')
    .replace('/*样式*/', () => read('界面/样式.css')+'\n'+read('界面/工作区.css'))
    .replace('/*程序*/', () => [
      read('界面/运行.mjs'), "const binary = '" + bytes.toString('base64') + "'",
      'const books = ' + JSON.stringify(books).replaceAll('<','\\u003c'),
      read('界面/面板.mjs'), read('界面/编辑.mjs'), read('界面/逐笔.mjs'),
      read('界面/回归.mjs'), read('界面/草稿.mjs'),
      read('界面/工作区.mjs'),read('界面/因果图.mjs'),read('界面/家谱.mjs'),read('界面/演变.mjs'),read('界面/叙事.mjs'),read('界面/写作.mjs'),read('界面/选写.mjs'),
      "books.forEach((text,i)=>$('book').add(new Option(simulate(text).title,String(i))))",
      'setBook(0)', 'restoreDrafts()'
    ].join('\n'))
  const out = additional.length ? '发行/个人书稿.html' : '发行/小说世界引擎.html'
  fs.writeFileSync(file(out), html)
}
if (process.argv[1] && path.resolve(process.argv[1])===fileURLToPath(import.meta.url))
  build(process.argv.slice(2).map(p=>fs.readFileSync(p,'utf8')))
