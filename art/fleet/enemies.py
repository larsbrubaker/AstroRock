"""Hand-authored cross-sections in ship coordinates. Loaded by build.py."""


def loft(label,mat,sections,side=1):
    # Each section specifies station along the keel, center, half beam and rise.
    points=[]
    faces=[]
    n=32
    for y,x,z,w,h in sections:
        for j in range(n):
            a=tau*j/n
            points.append((side*x+w*cos(a),y,z+h*sin(a)))
    for i in range(len(sections)-1):
        for j in range(n):
            k=i*n+j
            l=i*n+(j+1)%n
            faces.append((k,k+n,l+n,l))
    faces.extend([tuple(range(n)),tuple(reversed(range(len(points)-n,len(points))))])
    obj=solid(label,mat,points,faces)
    for face in obj.data.polygons:
        face.use_smooth=len(face.vertices)==4
    sub=obj.modifiers.new('Fairing','SUBSURF')
    sub.levels=sub.render_levels=2
    return obj


def panel(name,mat,outline,z,depth):
    # Thin, bevelled forged plates with their own edge highlights.
    n=len(outline)
    if sum(a*d-b*c for (a,b),(c,d) in zip(outline,outline[1:]+outline[:1])) < 0:
        outline=outline[::-1]
    points=[(x,y,z+h) for h in (-depth,depth) for x,y in outline]
    faces=[tuple(reversed(range(n))),tuple(range(n,2*n))]
    for j in range(n):
        k=(j+1)%n
        faces.append((j,k,n+k,n+j))
    obj=solid(name,mat,points,faces)
    bevel=obj.modifiers.new('Ground edge','BEVEL')
    bevel.width=depth*.65
    bevel.segments=2


def nozzle(x,y,z,r):
    def p(t):return (x,y+t*r,z)
    rod('Cowl',steel,p(-.1),p(1.8),r*.92,r,32)
    rod('Heat shield',dark,p(-.15),p(.24),r*.86,r*.99,32)
    rod('Exhaust lip',rim,p(-.18),p(.02),r*.9,r*.92,32)
    rod('Throat',dark,p(-.20),p(-.18),r*.78,sides=32)
    oval('Igniter',ember,p(-.23),(r*.59,r*.48,r*.59))
    rod('Compression ring',rim,p(.48),p(.60),r*.99,sides=32)
    for j in range(12):
        a=tau*j/12
        offset=Vector((cos(a),0,sin(a)))*(.94*r)
        rod('Cooling rib',steel,Vector(p(.04))+offset,Vector(p(.47))+offset,r*.059,sides=6)


def hunter():
    rod('Axial cannon',dark,(0,8,-.6),(0,20,-4),.8,.27)
    rod('Muzzle',rim,(0,18.7,-3.65),(0,20.6,-4.2),.48,.35)
    loft('Keel',steel,[(-15,0,0,3,2),(-12,0,0,7,5),(-7,0,0,8,6),
         (1,0,0,6,5),(8,0,0,5,3),(12,0,-1,1.6,1.4)])
    loft('Smoke glass',glass,[(-8,0,5,1,1),(-2,0,3.6,3.3,3.2),
         (6,0,2,3.5,2.6),(11,0,0,.55,.65)])
    for s in SIDES:
        loft('Crescent',rim,[(-15,4,-2,.1,.1),(-12,9,-1,4,1.9),
            (-7,10.7,-.8,7.4,2.55),(-1,12,-.6,8.6,2.7),(6,14,-.5,7.9,2.6),
            (13,14.5,-1,6.6,1.7),(19,12,-4,3.9,1.2),(24,6,-6,.08,.08)],s)
        rod('Glazing rail',rim,(2.35*s,-3,5.68),(2.2*s,6,3.6),.21,.13)
        rod('Wing root',dark,(4*s,-5,-1),(13*s,-5,-1),2.6,1.6)
        loft('Gun well',dark,[(-10,12,.9,.2,.22),(-4,12,1.38,2.6,1.1),
            (3,12,1.48,2.2,1.15),(11,12,.32,.15,.25)],s)
        for y in (-6,-4.8,-3.6):
            rod('Louvers',steel,(14*s,y,1.85),(16.9*s,y,1.38),.23,.12,8)
        oval('Tip marker',gold,(10*s,20,-3.85),(.43,.62,.32))
        loft('Wing spine',steel,[(-10,11,0,.5,.3),(-5,12,1,2,1.5),
            (3,12,1.6,1.3,1.3),(10,11,.5,.1,.1)],s)
        oval('Wing light',ember,(12*s,3.5,2.85),(.7,1.12,.52))
        rod('Emitter',dark,(12*s,4,2.3),(12*s,8,1.7),.38,.14)
        rod('Dorsal vane',dark,(6.1*s,-6,1),(6.2*s,-16,12),1.6,.08,4)
        oval('Engine',steel,(3.25*s,-9,2),(3.3,7,3.9))
        nozzle(3.25*s,-16,2,2.84)


def bomber():
    loft('Fuselage',steel,[(-13,0,-5,3,4),(-7,0,-4,11,11),(1,0,-3,13,13),
         (9,0,-4,11,10),(14,0,-4,6,6),(15,0,-4,.6,.45)])
    oval('Canopy rim',steel,(0,5,1),(8.3,9,9.3))
    oval('Cobalt canopy',glass,(0,6.4,1.5),(7.35,9.3,9.35))
    loft('Chin',steel,[(-2,0,-9,5,3),(5,0,-12,8,6),(10,0,-12,7.5,5),(13,0,-11,6,4)])
    for z in (-15,-9):
        panel('Scoop',rim,[(-7,5),(7,5),(7,13),(-7,13)],z,.57)
    for i in range(5):
        rod('Intake',dark,(-6.3,13,-14+i),(6.3,13,-14+i),.37)
    rod('Turret race',dark,(0,-3.5,6.2),(0,-3.5,7.4),5.8,5.6,32)
    rod('Turret trim',rim,(0,-3.5,7.42),(0,-3.5,7.8),5.35,sides=32)
    oval('Turret',steel,(0,-3.5,5.8),(5.35,5,4.2))
    for s in SIDES:
        rod('Turret sight',dark,(s*1.4,-5,9.7),(s*1.4,-9,8.4),.45,.28)
        for k in range(4):
            rod('Shoulder grille',dark,(s*6.3,-2.5+k,5.45),(s*8.7,-2.5+k,3.91),.24,sides=8)
        x=s*6
        oval('Nacelle',steel,(x,-6,-6),(5.35,9,6))
        nozzle(x,-14,-6,4.7)
        loft('Swept stabilizer',rim,[(-16,15,16,.08,.08),(-12,14,15,.48,1.7),(-8,13,12,.9,4),
             (-5,12,5,1.25,10),(-2,10,3,1.75,6),(4,8,0,1.5,3),(7,7,-1,.1,.2)],s)
        rod('Side bell',steel,(7*s,0,-5),(14*s,0,-5),6.5,5.7,32)
        rod('Turbine trim',rim,(13*s,0,-5),(14.35*s,0,-5),6.3,6,32)
        for k in range(16):
            a=tau*k/16
            y,z=5.7*cos(a),5.7*sin(a)
            rod('Side intake vane',steel,(11*s,y,z-5),(13*s,y,z-5),.34,sides=6)
        rod('Collar',dark,(14*s,0,-5),(14.3*s,0,-5),5.2,sides=32)
        oval('Side engine',ember,(14.3*s,0,-5),(2.2,4.7,4.7))


def fast():
    loft('Spine',dark,[(-18,0,-2,1.8,1.7),(-18,0,-1,3.4,4),(-9,0,-1,4.6,5),
         (7,0,0,3,3),(14,0,-2,.55,.6)])
    oval('Windshield',glass,(0,8,1.4),(2.6,6,2))
    rod('Tail cap',rim,(0,-19,-1),(0,-16,-1),2.6,3.65)
    rod('Lance',rim,(0,8,-.5),(0,16,-2),.68,.11)
    for s in SIDES:
        for i in range(7):
            rod('Radiator',steel,(s*1.6,-12+i*2,3.6),(s*3.5,-12+i*2,1.8),.32,sides=8)
        for z in (-6.6,3.7):
            x=9.05*s
            rod('Pylon',dark,(0,-9,0),(x,-9,z),2.6,2)
            rod('Pod',steel,(x,-19,z),(x,2,z),4.8,4.25,32)
            for y,r in [(-17,4.96),(-.6,4.53),(2.3,4.37)]:
                rod('Gasket',dark,(x,y-.47,z),(x,y,z),r-.06,sides=32)
                rod('Band',rim,(x,y,z),(x,y+.68,z),r,sides=32)
            rod('Intake casing',rim,(x,2,z),(x,5,z),4.29,3.68,32)
            rod('Intake',dark,(x,5,z),(x,5.25,z),3.24,sides=32)
            oval('Intake beacon',ember,(x,5.3,z),(1.24,.6,.76))
            for a in (0,pi/2,pi,3*pi/2):
                def rail(y,r):return (x+cos(a)*r,y,z+sin(a)*r)
                rod('Pod channel',dark,rail(-16,4.53),rail(-1,4.05),.68,.48,10)
                rod('Stringer',steel,rail(-16,4.92),rail(-1,4.35),.28,.22,8)
            rod('Tail spike',steel,(x+3*s,-15,z),(x+5*s,-23,z+1),1.1,.07,4)
            nozzle(x,-22.6,z,4.35)
            rod('Brace',steel,(0,1,0),(x,0,z),1.6,2)
            oval('Running light',ember,(x,0,z+4.33),(.52,.32,.23))
        rod('Boom',steel,(0,9,0),(s*7,14,-2),1.3,1)
        edge=[(3,10),(6,11),(9,9),(8,12),(12,11),(5,22),(7,17),(4,19),(4.9,15),(2,16)]
        panel('Barbed spear',rim,[(s*x,y) for x,y in edge],-2,.73)
        rod('Blade ridge',steel,(s*9,12,-1.3),(s*5,22,-2),.92,.04,4)
