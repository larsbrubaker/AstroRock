"""Other moving artwork. Loaded by build.py with its modeling helpers."""


def razor():
    # One continuous ring of nine honed teeth around the domed hub.
    edge=[]
    for j in range(9):
        for a,r in [(-.35,9.5),(-.24,10.6),(0,15.05),(.12,11.7),(.22,9.85)]:
            angle=tau*j/9+a
            edge.append((r*cos(angle),r*sin(angle)))
    n=len(edge)
    verts=[(x*s,y*s,z) for s,z in [(.945,-1.0),(1,0),(.945,1.0)] for x,y in edge]
    faces=[tuple(reversed(range(n))),tuple(range(2*n,3*n))]
    for j in range(n):
        k=(j+1)%n
        for i in (0,n):
            faces.append((i+j,i+k,i+k+n,i+j+n))
    solid('Nine tooth cutter',rim,verts,faces)
    rod('Hub seam',dark,(0,0,-1),(0,0,1),9.12,sides=64)
    oval('Domed hub',steel,(0,0,0),(9.18,9.18,5.55))


def solid(name,mat,points,faces):
    mesh=bpy.data.meshes.new(name)
    mesh.from_pydata(points,[],faces)
    mesh.update()
    obj=bpy.data.objects.new(name,mesh)
    bpy.context.collection.objects.link(obj)
    bpy.context.view_layer.objects.active=obj
    return finish(name,mat,False)


def spike():
    # Separate curved plates with dark radial walls and a violet inner core.
    core=paint('Charge',(.18,.01,.44),.5)
    oval('Reactor',core,(0,0,0),(11,11,11))
    from itertools import product
    for index,signs in enumerate(product(SIDES,repeat=3),1):
        def point(v,r):
            return Vector(tuple(a*b for a,b in zip(signs,v))).normalized()*r
        steps=10
        points=[]
        faces=[]
        for i in range(steps+1):
            for j in range(steps+1-i):
                p=point((i+.23,j+.23,steps-i-j+.23),13.25)
                k=len(points)
                points.append(p)
                if i+j<steps:
                    faces.append((k,k+steps+1-i,k+1))
                if i+j<steps-1:
                    faces.append((k+1,k+steps+1-i,k+steps+2-i))
        if signs[0]*signs[1]*signs[2]<0: faces=[f[::-1] for f in faces]
        plate=animated(solid('Shell',rim,points,faces),index)
        plate.data.polygons.foreach_set('use_smooth',[True]*len(faces))
        plate.data.materials.append(dark)
        wall=plate.modifiers.new('Inner wall','SOLIDIFY')
        wall.thickness=2.2
        wall.material_offset=1
        for axis in [(1,1,1),(1,.32,.32),(.32,1,.32),(.32,.32,1)]:
            n=point(axis,1)
            long=axis==(1,1,1)
            animated(rod('Socket',dark,n*12.2,n*13.35,2.65,2.22),index)
            animated(rod('Spike',rim,n*13.18,n*(23.65 if long else 17.2),2.39,.055),index)


def cage(spread):
    metal=gold if spread else rim
    for s in SIDES:
        for t in SIDES:
            for axis in range(3):
                a=[s*10.28,t*10.28]
                a.insert(axis,-10.28)
                b=a.copy()
                b[axis]=10.28
                rod('Frame',metal,a,b,1.32,sides=16)
    for j in range(9 if spread else 3):
        animated(oval('Round',(blue,ember,yellow)[j%3],(0,0,0),(2.2,)*3),j+1)


def power():
    oval('Charge',ember,(0,0,0),(7.1,)*3)
    for j in range(48):
        def ring(k):
            a=k*tau/48
            return (11.6*cos(a),11.6*sin(a),0)
        animated(rod('Orbit',rim,ring(j),ring(j+1),.54,sides=8),1)
    for j in range(3):
        animated(oval('Satellite',yellow,(0,0,0),(2.7,)*3),j+2)
        for k in range(16):
            animated(rod('Wake',yellow,(k*.8,0,0),((k+1)*.8,0,0),2.2-.13*k,2.07-.13*k,8),j+5)


def gun(upgrade):
    grip=paint('Lemon' if upgrade else 'Candy apple',
        (.8,.62,.016) if upgrade else (.43,.007,.003),.35,.23)
    r=4.18 if upgrade else 3.46
    x0=-11.4 if upgrade else -10.7
    rod('Grip',grip,(x0,0,0),(-2,0,0),r,r*.73,32)
    oval('Heel',grip,(x0,0,0),(2.5,r,r))
    for x in (-10,-8,-6):
        rod('Grip rib',grip,(x,0,0),(x+.34,0,0),r*(1-(x-x0)*.028)+.09,sides=32)
    rod('Breech',dark,(-2,0,0),(6,0,0),2.15,1.5)
    for x in (-2,2.8,4.7):
        rod('Band',steel,(x,0,0),(x+.48,0,0),2.13 if x<0 else 1.84)
    for s in (SIDES if upgrade else [0]):
        rod('Barrel',steel,(4,s,0),(13,1.36*s,0),1.36,1.03)
        rod('Muzzle',rim,(11,1.36*s,0),(13.5,1.36*s,0),1.48,1.27)
        rod('Bore',dark,(13.5,1.36*s,0),(13.6,1.36*s,0),.77)


def guitar():
    lacquer=paint('Sunburst',(.86,.16,.012),.26)
    wood=paint('Rosewood',(.14,.033,.014),.1)
    def slab(name,mat,outline,mid,depth,rounding):
        n=len(outline)
        points=[(x,y,z) for z in [mid-depth,mid+depth] for x,y in outline]
        obj=solid(name,mat,points,[tuple(reversed(range(n))),tuple(range(n,2*n))]+
                  [(i,(i+1)%n,(i+1)%n+n,i+n) for i in range(n)])
        bevel=obj.modifiers.new('Rolled binding','BEVEL')
        bevel.width=rounding
        bevel.segments=3
        return obj
    slab('Flying V',lacquer,[(-23.7,-10.04),(-4.64,-2.29),(-2.64,0),
                            (-4.64,2.29),(-23.7,10.38),(-18.3,.17)],0,1.18,.41)
    slab('Neck',gold,[(-7,-1.55),(20,-1.33),(20,1.33),(-7,1.55)],.38,.77,.34)
    slab('Fingerboard',wood,[(-7,-1.48),(20,-1.25),(20,1.25),(-7,1.48)],1.23,.17,.09)
    slab('Headstock',lacquer,[(18.4,-2.36),(27.26,-3.04),(27.26,-1.09),
                               (21.25,2.19),(18.4,2.37)],-.38,.85,.27)
    for j in range(21):
        x=19.2-37.2*(1-2**(-j/12))
        rod('Fret',rim,(x,-1.35,1.42),(x,1.35,1.42),.075,sides=6)
    for s in SIDES:
        for x in [20.2,22.8,25.4]:
            y=-.26*(x-19)-.13
            rod('Key',rim,(x,y,-.24),(x,y+s*3.16,-.26),.25)
            oval('Peg',rim,(x,y+s*3.16,-.26),(.67,.62,.56))
            rod('Post',gold,(x,y+s*.73,.5),(x,y+s*.73,1.7),.28)
        for y in [.18,.53,.86]:
            rod('String',rim,(-14,s*y,1.82),(19.4,s*y,1.56),.055,sides=6)
    for x in [-14,-11,-8]:
        slab('Pickup housing',dark,[(x-.61,-2),(x+.61,-2),(x+.61,2),(x-.61,2)],1.42,.16,.1)
        rod('Pickup',rim,(x,-1.82,1.57),(x,1.82,1.57),.24,sides=8)
    for x,y in [(-13.5,-4.35),(-15.6,-4.85),(-16.8,-3.21)]:
        rod('Volume and tone',gold,(x,y,1.22),(x,y,1.87),.61,.52)
        rod('Knob cap',rim,(x,y,1.87),(x,y,1.91),.41)
    for j in [3,5,7,9,12,15,17,19]:
        x=19.2-37.2*(1-2**(-(j-.5)/12))
        oval('Pearl inlay',rim,(x,0,1.405),(.23,.31,.035))
