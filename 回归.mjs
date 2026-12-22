import fs from 'node:fs'
import { createWorld, compareRuns, summaryOf } from './界面/运行.mjs'

const args=process.argv.slice(2)
const paths=args.filter(arg=>!arg.startsWith('--'))
try{
  if(paths.length!==2 || args.some(arg=>arg.startsWith('--') && !['--serial','--json'].includes(arg)))
    throw Error('用法：node 回归.mjs 原稿.md 改稿.md [--serial] [--json]')
  const simulate=createWorld(fs.readFileSync(new URL('./发行/storyworld_core.wasm',import.meta.url)))
  const [before,after]=paths.map(path=>simulate(fs.readFileSync(path,'utf8')))
  const report=compareRuns(before,after,{serial:args.includes('--serial')})
  if(args.includes('--json'))console.log(JSON.stringify(report,null,2))
  else{
    console.log(summaryOf(report))
    for(const message of report.errors)console.log(message)
    for(const {id,line,originalLine,fields} of report.events){
      const location=line?'改稿第 '+line+' 行':originalLine?'原稿第 '+originalLine+' 行':'自动事件'
      console.log(location,id,fields.join('、'))
    }
    for(const s of report.states)console.log('终态',s.key,s.before??'无','→',s.after??'无')
    if(!report.errors.length)for(const item of report.pending)console.log(item)
  }
  process.exitCode=report.errors.length?2:Number(Boolean(report.events.length || report.states.length))
}catch(error){
  console.error(error.message)
  process.exitCode=2
}
