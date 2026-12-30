'use strict';
const $ = id => document.getElementById(id);
const icons = {
  folder:'M3 19V5a1 1 0 0 1 1-1h5l2.5 3H20a1 1 0 0 1 1 1v11a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1Z M3 10h18',
  swap:'M7 20V4m-4 4 4-4 4 4m6-4v16m-4-4 4 4 4-4',
  phone:'M7 2h10q2 0 2 2v16q0 2-2 2H7q-2 0-2-2V4q0-2 2-2Zm4 17h2',
  help:'M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0Zm-13-3a3 3 0 1 1 4 2.8c-.8.4-1 1-1 2M12 17v.1',
  settings:'m9.5 3 .45-1h4.1l.75 2.6 2 .95 2.6-.63 2 3.4-1.88 2.05v3.26l1.88 2.05-2 3.4-2.6-.63-2 .95-.75 2.6h-4.1l-.75-2.6-2-.95-2.6.63-2-3.4 1.88-2.05v-3.26L2.6 8.32l2-3.4 2.6.63 2-.95ZM15.4 12a3.4 3.4 0 1 1-6.8 0 3.4 3.4 0 1 1 6.8 0Z',
  refresh:'M20 10a8.2 8.2 0 0 0-14-4L3 9m0-5v5h5m-4 5a8.2 8.2 0 0 0 14 4l3-3m0 5v-5h-5',
  eject:'M4 15h16l-8-11Zm0 4h16',drive:'M3 14l3-9h12l3 9v5H3ZM3 14h18m-4 2.5h.3',
  upload:'M12 16V3M7 8l5-5 5 5M3 14v5a1 1 0 0 0 1 1h16a1 1 0 0 0 1-1v-5',
  download:'M12 3v13m-5-5 5 5 5-5M3 15v4a1 1 0 0 0 1 1h16a1 1 0 0 0 1-1v-4',
  new:'M10 20H4q-1 0-1-1V5q0-1 1-1h5l3 3h8q1 0 1 1v3m-4 2v8m-4-4h8',
  eye:'M2 12Q12 -4 22 12 12 28 2 12ZM15.2 12a3.2 3.2 0 1 1-6.4 0 3.2 3.2 0 1 1 6.4 0Z',
  search:'M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0Zm-2 5 6 6',
  up:'M12 20V4m-7 7 7-7 7 7',right:'m9 6 6 6-6 6',asc:'m6 15 6-6 6 6',desc:'m6 9 6 6 6-6',x:'M6 6l12 12M6 18 18 6',
  image:'M5 3h14q2 0 2 2v14q0 2-2 2H5q-2 0-2-2V5q0-2 2-2ZM3 17l5-5 4 4 4-5 5 6M11 8a1.5 1.5 0 1 1-3 0 1.5 1.5 0 1 1 3 0Z',
  video:'M5 3h14q2 0 2 2v14q0 2-2 2H5q-2 0-2-2V5q0-2 2-2Zm5 5 6 4-6 4Z',
  music:'M9 17V6l11-3v12M9 17a3 3 0 1 1-6 0 3 3 0 1 1 6 0Zm11-2a3 3 0 1 1-6 0 3 3 0 1 1 6 0Z',
  doc:'M5 3h9l5 5v13H5Zm9 0v6h5M9 13h6m-6 4h4',file:'M5 3h9l5 5v13H5Zm9 0v6h5'
};
function icon(type){
  const ns='http://www.w3.org/2000/svg',svg=document.createElementNS(ns,'svg'),path=document.createElementNS(ns,'path');
  svg.setAttribute('viewBox','0 0 24 24');svg.classList.add('ico');svg.setAttribute('aria-hidden','true');
  path.setAttribute('d',icons[type]);svg.append(path);return svg;
}
document.querySelectorAll('[data-icon]').forEach(el=>el.prepend(icon(el.dataset.icon)));
function element(type,cls='',text=''){
  const el=document.createElement(type);el.className=cls;el.textContent=text;return el;
}
function button(text,onclick,ico){
  const b=element('button');b.onclick=onclick;
  if(ico)b.append(icon(ico));
  b.append(element('span','ellipsis',text));b.title=text;return b;
}
function kind(item){
  if(item.folder)return 'folder';
  const ext=item.name.split('.').pop().toLowerCase();
  for(const [k,extensions] of Object.entries({
    image:'png jpg jpeg heic webp gif raw bmp dng tiff avif',video:'mp4 mkv mov avi 3gp webm m4v',
    music:'mp3 ogg m4a wav flac opus aac',doc:'pdf doc docx txt rtf csv xlsx md epub'
  }))if(extensions.split(' ').includes(ext))return k;
  return 'file';
}
function bytes(n){
  let i=0;while(n>=1000&&i<5){i++;n/=1000;}
  return n.toFixed(i&&n<100?1:0)+' '+['B','KB','MB','GB','TB','PB'][i];
}
const plural=(n,what)=>n+' '+what+(n===1?'':'s');
function empty(into,ico,title,detail){
  const box=element('div','empty');box.append(icon(ico),element('b','',title),element('span','',detail));into.replaceChildren(box);
}
let state={items:[],path:[],revision:0,volumes:[]},tab='files',busy='',job=null,historyItems=[];
let shown=[],selected=new Set(),anchor=-1,sort='name',asc=true,autoScan=true,hidden=false,usbPending=false;
let toastTimer,usbTimer;
const dateFmt=new Intl.DateTimeFormat(undefined,{year:'numeric',month:'short',day:'numeric'});
const collator=new Intl.Collator(undefined,{numeric:true,sensitivity:'base'});
const post=(action,extra={})=>window.webkit.messageHandlers.ferry.postMessage({action,revision:state.revision,...extra});
function toast(message,error=false,saved=[]){
  clearTimeout(toastTimer);
  $('message').textContent=message;$('message').classList.toggle('error',error);
  $('show').hidden=!saved.length;$('show').onclick=()=>post('reveal',{paths:saved});
  $('toast').hidden=false;
  if(!error)toastTimer=setTimeout(()=>$('toast').hidden=true,4700);
}
$('closeToast').onclick=()=>$('toast').hidden=true;
function switchTab(next){
  tab=next;
  for(const id of ['files','transfers']){
    $(id+'Tab').classList.toggle('selected',id===next);
    $(id+'Page').hidden=id!==next;
  }
  $('heading').textContent=next==='files'?'Files':'Transfers';
  if(next==='transfers')showHistory();
  else if(state.device)requestAnimationFrame(paint);
}
$('filesTab').onclick=()=>switchTab('files');
$('transfersTab').onclick=()=>switchTab('transfers');

function controls(){
  const online=!!state.device, scanning=busy==='scan';
  $('status').className=busy?'busy':online?'online':'';
  $('status').textContent=scanning?'Scanning…':job?'Transferring…':busy&&busy!=='picker'?'Reading phone…':online?'Connected via USB':'No device connected';
  for(const id of ['scan','helpScan','disconnect','refresh','up','mkdir','upload','download','preview','all'])$(id).disabled=!!busy;
  document.querySelectorAll('.row input').forEach(c=>c.disabled=!!busy);
  $('scan').classList.toggle('spin',scanning);
  $('refresh').classList.toggle('spin',busy==='refresh');
  $('up').disabled||=state.path.length<2;
  const volume=state.volumes.find(v=>v.id===state.volume);
  $('mkdir').disabled||=!volume||volume.readonly;
  $('upload').disabled||=$('mkdir').disabled;
  $('download').disabled||=!selected.size;
  $('preview').disabled||=selected.size!==1||!shown.some(i=>selected.has(i.id)&&!i.folder);
  $('all').disabled||=!shown.length;
  $('search').disabled=!!busy;
  $('all').checked=shown.length>0&&selected.size===shown.length;
  $('all').indeterminate=selected.size>0&&selected.size<shown.length;
  $('summary').replaceChildren(element('span','',selected.size?selected.size+' of '+shown.length+' selected':plural(shown.length,'item')),
    element('span','',selected.size?'⌘S to save to Mac':'Double-click to open or preview'));
}
function issue(action,extra={},requested=false){
  if(busy)return;
  manual=requested;$('toast').hidden=true;busy=action;controls();post(action,extra);
}
function updateDevice(){
  const connected=!!state.device;
  $('welcome').hidden=connected;$('device').hidden=!connected;$('browser').hidden=!connected;
  $('deviceName').textContent=state.device||'';$('deviceName').title=state.device||'';
  $('volumes').replaceChildren();$('space').replaceChildren();$('crumbs').replaceChildren();
  for(const vol of state.volumes){
    const b=button(vol.name,()=>{if(!busy){switchTab('files');issue('volume',{id:vol.id})}},'drive');
    if(vol.id===state.volume){
      b.classList.add('selected');
      if(vol.capacity){
        const track=element('div','track'),bar=element('div');
        bar.style.width=Math.max(0,100*(1-vol.free/vol.capacity))+'%';
        track.append(bar);$('space').append(track,bytes(vol.free)+' of '+bytes(vol.capacity)+' free');
      }
      if(vol.readonly)$('space').append(element('small','','Read-only'));
    }
    $('volumes').append(b);
  }
  state.path.forEach((p,i)=>{
    if(i)$('crumbs').append(icon('right'));
    const b=button(p.name,()=>issue('back',{id:p.id}));b.disabled=i===state.path.length-1;$('crumbs').append(b);
  });
  $('crumbs').scrollLeft=$('crumbs').scrollWidth;
}
function apply(next,keep=false){
  state=next;
  if(!keep){$('search').value='';selected.clear();$('list').scrollTop=0;}
  updateDevice();filter(!keep);
}
function filter(reset=true){
  const q=$('search').value.trim().toLowerCase();
  shown=state.items.filter(i=>(hidden||!i.name.startsWith('.'))&&i.name.toLowerCase().includes(q));
  shown.sort((a,b)=>Number(b.folder)-Number(a.folder)||(asc?1:-1)*((sort==='name'?0:a[sort]-b[sort])||collator.compare(a.name,b.name)));
  selected=new Set(shown.filter(i=>selected.has(i.id)).map(i=>i.id));anchor=-1;
  document.querySelectorAll('[data-sort]').forEach(b=>{
    b.querySelector('svg')?.remove();if(b.dataset.sort===sort)b.append(icon(asc?'asc':'desc'));
  });
  $('rows').style.height=shown.length?shown.length*46+'px':'100%';
  if(reset)$('list').scrollTop=0;
  controls();paint();
}
$('search').oninput=()=>filter();
document.querySelectorAll('[data-sort]').forEach(b=>b.onclick=()=>{
  asc=sort===b.dataset.sort?!asc:b.dataset.sort==='name';sort=b.dataset.sort;filter();
});
const rowHeight=46;
function paint(){
  if(!state.device||tab!=='files')return;
  if(!shown.length)return empty($('rows'),$('search').value?'search':'folder',$('search').value?'No matching files':'This folder is empty',
    $('search').value?'Try a different name.':state.items.length?'Turn on hidden items in Settings to see more.':'Use Send to phone to add files.');
  const list=$('list'),first=Math.max(0,Math.floor(list.scrollTop/rowHeight)-4),last=Math.min(shown.length,first+Math.ceil(list.clientHeight/rowHeight)+9);
  const output=document.createDocumentFragment();
  for(let i=first;i<last;i++){
    const item=shown[i],type=kind(item),row=element('div','row columns');
    row.style.top=i*rowHeight+'px';row.dataset.index=i;row.setAttribute('role','option');
    row.setAttribute('aria-selected',selected.has(item.id));row.setAttribute('aria-posinset',i+1);row.setAttribute('aria-setsize',shown.length);
    const check=element('input');check.type='checkbox';check.tabIndex=-1;check.disabled=!!busy;check.checked=selected.has(item.id);check.setAttribute('aria-label','Select '+item.name);
    const name=element('div','filename '+type);name.title=item.name;name.append(icon(type),element('bdi','ellipsis',item.name));
    const date=new Date(item.modified*1000);
    row.append(check,name,element('span','',item.modified>0&&isFinite(date)?dateFmt.format(date):'—'),element('span','',item.folder?'—':bytes(item.size)));
    output.append(row);
  }
  $('rows').replaceChildren(output);
}
$('list').onscroll=()=>requestAnimationFrame(paint);
window.addEventListener('resize',paint);
function select(i,toggle,range){
  const id=shown[i].id;
  if(range&&anchor>=0){
    if(!toggle)selected.clear();
    shown.slice(Math.min(i,anchor),Math.max(i,anchor)+1).forEach(v=>selected.add(v.id));
  }else{
    if(!toggle)selected.clear();
    if(toggle&&selected.has(id))selected.delete(id);else selected.add(id);
    anchor=i;
  }
  controls();
  for(const row of $('rows').querySelectorAll('.row')){
    const checked=selected.has(shown[+row.dataset.index].id);
    row.setAttribute('aria-selected',checked);row.firstChild.checked=checked;
  }
}
$('rows').onclick=e=>{
  const row=e.target.closest('.row');if(busy||!row)return;
  if(e.detail===2&&e.target.tagName!=='INPUT'){openItem(shown[+row.dataset.index]);return;}
  $('list').focus({preventScroll:true});
  select(+row.dataset.index,e.metaKey||e.target.tagName==='INPUT',e.shiftKey);
};
function openItem(item){
  if(!item||busy)return;
  if(item.folder)issue('enter',{id:item.id});
  else{selected=new Set([item.id]);controls();paint();transfer('preview');}
}
function selectAll(checked){
  selected=new Set(checked?shown.map(i=>i.id):[]);anchor=-1;controls();paint();
}
$('all').onchange=()=>selectAll($('all').checked);
$('up').onclick=()=>issue('back',{id:state.path.at(-2).id});
$('disconnect').onclick=()=>{switchTab('files');issue('disconnect')};
$('scan').onclick=()=>issue('scan',{},true);
$('refresh').onclick=()=>issue('refresh');

function start(action,name,count){
  if(action!=='upload'){name=shown.find(i=>selected.has(i.id))?.name||'Selection';count=selected.size;}
  job={action,name:count>1?name+' + '+(count-1)+' more':name};
  busy=action;$('badge').hidden=false;$('badge').textContent='1';
  $('progress').hidden=false;$('cancel').disabled=false;$('cancel').textContent='Cancel';
  $('copyName').textContent=job.name;$('percent').textContent='';$('bar').style.width='0%';
  $('counter').textContent=action==='preview'?'Preparing a temporary copy…':'Checking files…';
  $('direction').replaceChildren(icon(action==='preview'?'eye':action));controls();showHistory();
}
function transfer(action){
  if(busy||!state.device||$(action).disabled)return;
  $('toast').hidden=true;
  if(action==='preview')start(action);
  else{busy='picker';controls();}
  post(action,{ids:action==='upload'?[]:[...selected]});
}
for(const a of ['upload','download','preview'])$(a).onclick=()=>transfer(a);
$('cancel').onclick=()=>{post('cancel');$('cancel').disabled=true;$('cancel').textContent='Cancelling…'};
function showHistory(){
  $('clear').disabled=!historyItems.length;
  if(!historyItems.length)return empty($('history'),'swap',job?'Transfer in progress':'No transfers yet',job?'Progress appears below.':'Files you copy during this session will appear here.');
  $('history').replaceChildren();
  for(const entry of historyItems){
    const row=element('div','record'),ico=element('span'),details=element('div','grow'),title=element('strong','ellipsis',entry.name);
    ico.append(icon(entry.action));title.title=entry.name;
    details.append(title,element('small','',(entry.action==='upload'?'Mac to phone':'Phone to Mac')+' · '+entry.stats+' · '+entry.time));
    if(entry.error)details.append(element('small','error',entry.error));
    row.append(ico,details,element('span','state'+(entry.error?' failed':''),entry.cancelled?'Cancelled':entry.error?'Failed':'Complete'));
    if(entry.saved.length)row.append(button('Show in Finder',()=>post('reveal',{paths:entry.saved})));
    $('history').append(row);
  }
}
$('clear').onclick=()=>{historyItems=[];showHistory()};
function finish(e){
  const {report:r,cancelled}=e;
  const stats=[plural(r.files,'file'),r.folders?plural(r.folders,'folder'):'',bytes(r.bytes),r.renamed?r.renamed+' renamed':''].filter(Boolean).join(' · ');
  const error=cancelled?'Transfer cancelled.':e.error;
  if(job&&job.action!=='preview'){
    historyItems.unshift({...job,stats,error,cancelled,saved:r.saved,time:new Date().toLocaleTimeString([],{hour:'2-digit',minute:'2-digit'})});
    if(error)toast(error+' '+(r.files||r.folders?'Completed items were kept. ':'')+(job.action==='upload'?'Check the phone for any unfinished upload.':''),true,r.saved);
    else toast((job.action==='upload'?'Sent to phone':'Saved to Mac')+' · '+stats,false,r.saved);
  }else if(error)toast(error,true);
  job=null;busy='';$('progress').hidden=true;$('badge').hidden=true;
  apply(e.state,true);showHistory();
  if(e.refreshError)toast('Refresh failed. '+e.refreshError,true);
}
function modal(id){
  if($('modal').open)$('modal').close();
  $('modalTitle').textContent={settings:'Settings',help:'Connection help',new:'New folder'}[id];
  for(const name of ['settings','help','new'])$(name+'Body').hidden=name!==id;
  $('modal').showModal();
  if(id==='new'){$('folderName').value='';$('folderName').focus();}
}
$('help').onclick=()=>modal('help');$('settings').onclick=()=>modal('settings');
$('mkdir').onclick=()=>modal('new');
$('stopNew').onclick=$('closeModal').onclick=()=>$('modal').close();
$('helpScan').onclick=()=>{$('modal').close();switchTab('files');issue('scan',{},true)};
$('newBody').onsubmit=e=>{
  e.preventDefault();const name=$('folderName').value.trim();if(!name)return;
  $('modal').close();issue('mkdir',{name});
};
$('hidden').onchange=$('autoScan').onchange=()=>{
  autoScan=$('autoScan').checked;hidden=$('hidden').checked;post('prefs',{autoScan,hidden});filter();
};
function shortcut(action){
  if($('modal').open)return;
  if(action==='settings'||action==='help')return modal(action);
  if(action==='files'||action==='transfers')return switchTab(action);
  if(busy)return;
  if(action==='refresh'){switchTab('files');issue(state.device?'refresh':'scan',{},true);return;}
  if(!state.device||tab!=='files')return;
  if(action==='find')return $('search').focus();
  if(['upload','download','preview'].includes(action))transfer(action);
}
document.addEventListener('keydown',e=>{
  if($('modal').open||busy||!state.device||tab!=='files'||e.target.tagName==='INPUT'&&e.target.type!=='checkbox')return;
  if(e.metaKey&&e.key==='a'){e.preventDefault();selectAll(true)}
  if(e.key==='Escape')selectAll(false);
  if(e.key==='Backspace'||e.metaKey&&e.key==='ArrowUp'){e.preventDefault();$('up').click();}
  if((e.key===' '||e.key==='Enter')&&e.target.tagName!=='BUTTON'&&selected.size===1){
    e.preventDefault();openItem(shown.find(i=>selected.has(i.id)));
  }
  if(!e.metaKey&&['ArrowDown','ArrowUp'].includes(e.key)&&shown.length){
    e.preventDefault();const i=Math.min(shown.length-1,Math.max(0,anchor+(e.key==='ArrowUp'?-1:1)));
    select(i,false,false);const list=$('list');
    if(i*46<list.scrollTop)list.scrollTop=i*46;
    if((i+1)*46>list.scrollTop+list.clientHeight)list.scrollTop=(i+1)*46-list.clientHeight;
  }
});
function checkUSB(){
  if(!usbPending||busy||$('modal').open)return;
  usbPending=false;
  if(state.device)issue('refresh');else if(autoScan)issue('scan');
}
$('modal').onclose=()=>setTimeout(checkUSB,0);
window.receive=e=>{
  switch(e.type){
    case 'ready':
      autoScan=$('autoScan').checked=e.autoScan;hidden=$('hidden').checked=e.hidden;
      controls();if(autoScan)issue('scan');break;
    case 'usb':
      if(!state.device&&!e.attached)break;
      usbPending=true;clearTimeout(usbTimer);usbTimer=setTimeout(checkUSB,900);return;
    case 'shortcut':shortcut(e.action);return;
    case 'state':{
      const manualScan=busy==='scan'&&manual;
      busy='';manual=false;
      apply(e,!!e.error||e.action==='refresh'||e.action==='mkdir');
      if(e.error)toast(e.error,true);
      else if(e.action==='scan'&&!e.device&&manualScan)toast('No phone found. Check the cable and USB mode, then scan again.');
      else if(e.action==='disconnect')toast('Phone disconnected. You can unplug it now.');
      break;
    }
    case 'start':start(e.action,e.name,e.count);break;
    case 'dismiss':busy='';controls();break;
    case 'progress':{
      const u=e.update,pct=u.total?Math.min(100,Math.floor(u.done/u.total*100)):0;
      $('copyName').textContent=u.name;$('percent').textContent=pct+'%';$('bar').style.width=pct+'%';
      $('counter').textContent='File '+u.index+' of '+u.count+' · '+bytes(u.done)+' of '+bytes(u.total);break;
    }
    case 'finished':finish(e);break;
    case 'error':busy='';controls();toast(e.message,true);break;
  }
  if(usbPending&&!busy){clearTimeout(usbTimer);usbTimer=setTimeout(checkUSB,650);}
};
let manual=false;

post('ready');
