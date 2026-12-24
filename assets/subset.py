from fontTools.ttLib import TTFont
from fontTools import subset
from pathlib import Path
import sys
chars=''.join(map(chr,range(32,256)))+''.join(map(chr,range(0xac00,0xd7a4)))+''.join(map(chr,range(0x2000,0x3300)))
for suffix, weight in [('Text','Regular'),('Bold','Bold')]:
 font=TTFont(sys.argv[1]+'/Pretendard-'+weight+'.woff')
 opts=subset.Options()
 opts.hinting=False
 s=subset.Subsetter(opts);s.populate(text=chars);s.subset(font)
 font.flavor=None
 n=font['name']
 for i in (1,3,4,6,16,17):
  n.removeNames(nameID=i)
 for i,v in [(1,'Galpi Sans'),(2,weight),(3,'Galpi Sans '+weight),(4,'Galpi Sans '+weight),(6,'GalpiSans-'+weight)]:
  n.setName(v,i,3,1,1033)
 font.save('assets/Galpi'+suffix+'.ttf')
