import cairosvg,struct
P=lambda f,*a:struct.pack('<'+f,*a)
def res(t,i,data):
 return P('IIHHHHIHHII',len(data),32,65535,t,65535,i,0,4144 if t else 0,0,0,0)+data+bytes(-len(data)%4)
out=res(0,0,b'')
sizes=[16,24,32,40,48,64,256]
group=P('HHH',0,1,len(sizes))
for i,n in enumerate(sizes,1):
 b=cairosvg.svg2png(url='art.svg',output_width=n,output_height=n)
 open(f'{n}.png','wb').write(b)
 group+=P('BBBBHHIH',n%256,n%256,0,0,1,32,len(b),i)
 out+=res(3,i,b)
open('icon.res','wb').write(out+res(14,1,group))
