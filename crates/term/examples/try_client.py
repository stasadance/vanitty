import sys,os,ctypes,time,threading,base64,zlib,struct
k=ctypes.windll.kernel32
k.GetStdHandle.restype=ctypes.c_void_p
hin=ctypes.c_void_p(k.GetStdHandle(-10)); hout=ctypes.c_void_p(k.GetStdHandle(-11))
print('inmode',k.SetConsoleMode(hin,0x200),'outmode',k.SetConsoleMode(hout,0x7|0x8),flush=True)
got=[]
def rd():
    buf=ctypes.create_string_buffer(4096);n=ctypes.c_ulong()
    while k.ReadFile(hin,buf,4096,ctypes.byref(n),None): got.append(buf.raw[:n.value])
threading.Thread(target=rd,daemon=True).start()
def w(s):
    b=s.encode();n=ctypes.c_ulong(); k.WriteFile(hout,b,len(b),ctypes.byref(n),None)
log=open(sys.argv[1],'w')
def step(name,s,t=0.7):
    got.clear(); w(s); time.sleep(t); log.write(f'{name}: {b"".join(got)!r}\n'); log.flush()
step('DA1','\x1b[c'); step('kitty?','\x1b[?u'); step('push+?','\x1b[>1u\x1b[?u')
step('sixel','\r\n\x1bPq#0;2;100;0;0#0~~~~~~~~~~~~~~~~~~~~\x1b\\\r\n')
def ch(t,d): return struct.pack('>I',len(d))+t+d+struct.pack('>I',zlib.crc32(t+d))
png=b'\x89PNG\r\n\x1a\n'+ch(b'IHDR',struct.pack('>IIBBBBB',20,20,8,2,0,0,0))+ch(b'IDAT',zlib.compress((b'\0'+b'\0\xff\0'*20)*20))+ch(b'IEND',b'')
step('iterm','\x1b]1337;File=inline=1;size=%d:%s\x07\r\n'%(len(png),base64.b64encode(png).decode()))
w('READY')
for i in range(10):
    got.clear(); time.sleep(1); log.write(f'key {i}: {b"".join(got)!r}\n'); log.flush()
