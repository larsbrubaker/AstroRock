"""Fit the two rotating wire cubes to the original masks (scipy and numpy)."""
from pathlib import Path
import sys
import numpy as np
from scipy import ndimage as ndi
from scipy.optimize import least_squares
from scipy.spatial.transform import Rotation
from itertools import product
here=Path(__file__).resolve().parent
sys.path.insert(0,str(here.parent))
from sprites import cells

edges=np.array([np.roll([x,a,b],i) for i in range(3)
                for a,b in product([-1,1],repeat=2) for x in np.linspace(-1,1,23)])
out=here.parent.parent/'astrorock-core/src/cage_keys.wgsl'
with open(out,'w') as file:
    print('// Fitted in art/fleet/fit_cages.py. Quaternion tracks, xyzw.', file=file)
    for name,initial in [('rapid',[.02,.34,-.2]),('spred',[.9,.96,.55])]:
        masks=cells(name,24)>0
        fields=np.array([ndi.gaussian_filter(ndi.distance_transform_edt(~m)-ndi.distance_transform_edt(m),.65) for m in masks])
        def error(p,index):
            pos=Rotation.from_rotvec(p).apply(edges*10.28)
            xy=pos[:,:2]/(1-pos[:,2:]/116)
            return (ndi.map_coordinates(fields[index],[23.8-xy[:,1],23.8+xy[:,0]],order=1,cval=10)+1.5).clip(0)
        fits=[]
        for i in range(30):
            if i>1: initial=2*fits[-1]-fits[-2]
            if i==29 and name=="rapid": initial=[-.07,.40,.01]
            initial=least_squares(error,initial,args=(i,),max_nfev=50).x
            fits.append(initial)
        r=Rotation.from_rotvec(fits)
        print(name,np.linalg.norm((Rotation.from_quat(np.roll(r.as_quat(),1,axis=0)).inv()*r).as_rotvec(),axis=1).round(2))
        print('fn '+name+'_key(i: u32) -> vec4<f32> {\n    switch i {',file=file)
        for i,q in enumerate(r.as_quat()):
            label='case '+str(i)+'u' if i<29 else 'default'
            print('        '+label+': { return vec4<f32>(%.6f, %.6f, %.6f, %.6f); }'%tuple(q),file=file)
        print('    }\n}',file=file)
