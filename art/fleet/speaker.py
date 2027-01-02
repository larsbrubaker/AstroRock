"""Four horn speakers and the mirror ball. Each unit is one original pixel."""
def speaker():
    violet=paint('Ultraviolet',(.48,.085,.47),.4)
    lime=paint('Signal',(.018,.85,.064),.15)
    shadow=paint('Black enamel',(.009,.01,.019),.26)
    blue_rail=paint('Electric blue',(.002,.38,.88),.25)
    for j in range(4):
        a=j*pi/2
        n=Vector((cos(a),sin(a),0))
        t=Vector((-sin(a),cos(a),0))
        z=Vector((0,0,1))
        def at(d,x,h):return n*d+t*x+z*h
        def shell(label,material,part,sections):
            points=[]
            faces=[]
            for d,w,h in sections:
                points.extend([at(d,x,y) for x,y in [(-w,-h),(w,-h),(w,h),(-w,h)]])
            for i in range(len(sections)-1):
                for k in range(4):
                    l=(k+1)%4
                    faces.append((4*i+k,4*i+l,4*i+l+4,4*i+k+4))
            animated(solid(label,material,points,faces),part+j)
        shell('Flared bell',steel,1,[(11,5.3,6.25),(31.45,17.4,13.12),
             (31.78,17.13,12.83),(31.78,15.12,10.78),(31.45,14.94,10.54)])
        def section(depth):
            return (31.45-depth,14.94-.75*depth,10.54-.52*depth)
        last=0
        for depth in [1.50,3.65,5.80,7.95,10.1]:
            shell('Recess',shadow,25,[section(last),section(depth)])
            shell('Illuminated rail',blue_rail,6,[section(depth),section(depth+0.84)])
            last=depth+0.84
        shell('Throat',shadow,25,[section(last),section(15.1),(16.35,.01,.01)])
        animated(rod('Driver',dark,at(16,0,0),at(21,0,0),4.25,3.7,32),10+j)
        animated(rod('Phase plug',steel,at(21,0,0),at(29.55,0,0),3.7,1.52,32),10+j)
        animated(rod('Dust cap',rim,at(29.55,0,0),at(29.8,0,0),1.52,1.38),10+j)
        for side in SIDES:
            for pos in (at(25.7,0,side*10.94),at(25.7,side*13.92,0)):
                animated(oval('Level indicator',lime,pos,(1.22,1.22,1.22)),21+j)

    # Four polished bands about the chassis and a tapered lower shroud.
    animated(rod('Cabinet',dark,(0,0,-15),(0,0,12),19.2,19.4,64),16)
    animated(rod('Keel',steel,(0,0,-41.4),(0,0,-14.5),.28,16.8,48),16)
    for h in [-13.8,-9.6,-5.4,-1.2]:
        animated(rod('Equalizer',rim,(0,0,h),(0,0,h+3.25),19.74,19.98,48),17)
    animated(rod('Turntable',steel,(0,0,2),(0,0,12.1),20.3,20.3,64),14)
    animated(rod('Violet well',violet,(0,0,12.1),(0,0,12.3),17.6,sides=64),15)
    bpy.ops.mesh.primitive_torus_add(major_radius=18.1,minor_radius=2.55,
        major_segments=64,minor_segments=16,location=(0,0,12.2))
    animated(finish('Chrome surround',rim),14)
    animated(oval('Rear dome',steel,(-14,16,13),(14.25,14.25,10.26)),18)
    for x,y in [(-7,3.58),(7.18,3.58),(.04,-8.74)]:
        animated(rod('Aerial',rim,(x,y,12),(x,y,39.25),.90,.69),19)
        animated(oval('Beacon',violet,(x,y,39.25),(1.48,1.48,1.48)),20)
    animated(rod('Spindle',rim,(0,0,12),(0,0,17),1.6),19)
    bpy.ops.mesh.primitive_uv_sphere_add(segments=16,ring_count=10,radius=6.02,location=(0,0,18.1))
    animated(finish('Mirror tiles',rim,False),5)
