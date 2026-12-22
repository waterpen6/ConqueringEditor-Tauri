use super::Input;



pub fn bridge(image: &Input, nearest: &mut [i16], confident: &mut [bool], strength: &mut [f32]) {
    let (w, n) = (image.width, nearest.len());
    let brightness = |c: usize| *image.rgba[c * 4..c * 4 + 3].iter().max().unwrap();
    let neighbors = |c: usize| [if c % w > 0 { c - 1 } else { n }, if c % w + 1 < w { c + 1 } else { n },
        if c >= w { c - w } else { n }, if c + w < n { c + w } else { n }];
    let water: Vec<_> = image.fills.iter().map(|f| f[2]-f[0]-(f[1]-f[2]).max(0.0)*2.0>12.0).collect();
    if !water.iter().any(|&v| v) { return; }
    let mut owner = vec![usize::MAX; n]; let mut parent = vec![usize::MAX; n];
    let mut distance = vec![0u8; n]; let mut costs = vec![u16::MAX; n];
    let mut done = vec![false; n]; let mut bridged = vec![false; n];
    let mut depth: Vec<u8> = (0..n).map(|c| if nearest[c]>=0 && brightness(c)<180 {8} else {0}).collect();
    for c in 0..n { if c%w>0 {depth[c]=depth[c].min(depth[c-1]+1);} if c>=w {depth[c]=depth[c].min(depth[c-w]+1);} }
    for c in (0..n).rev() { if c%w+1<w {depth[c]=depth[c].min(depth[c+1]+1);} if c+w<n {depth[c]=depth[c].min(depth[c+w]+1);} }
    let mut buckets: Vec<Vec<usize>> = (0..12).map(|_| Vec::new()).collect(); let mut queued=0;
    for c in 0..n {
        if nearest[c]>=0 && confident[c] && water[nearest[c] as usize] && brightness(c)<160
            && image.rgba[c*4+2] as i16-image.rgba[c*4] as i16>8 {owner[c]=c;costs[c]=0;}
    }
    for c in 0..n { if owner[c]==c && neighbors(c).iter().any(|&v| v<n && owner[v]==usize::MAX && nearest[v]>=0 && brightness(v)<160) {
        buckets[0].push(c);queued+=1;
    } }
    let mut current=0usize; let mut path=Vec::new();
    while queued>0 {
        let Some(c)=buckets[current%12].pop() else {current+=1;continue;}; queued-=1;
        if done[c] || costs[c] as usize!=current {continue;} done[c]=true;
        for next in neighbors(c) {
            if next==n || nearest[next]<0 || brightness(next)>=160 {continue;}
            if !done[next] && costs[next]!=0 {
                if distance[c]>=32 {continue;}
                let cost=current+1+brightness(next) as usize/16;
                if cost>=costs[next] as usize {continue;}
                owner[next]=owner[c];parent[next]=c;distance[next]=distance[c]+1;costs[next]=cost as u16;
                buckets[cost%12].push(next);queued+=1;
            } else if owner[next]!=owner[c] {
                let (a,b)=(owner[c],owner[next]);let length=distance[c] as usize+distance[next] as usize+1;
                let straight=((a%w).abs_diff(b%w) as f64).hypot((a/w).abs_diff(b/w) as f64);
                if length>64 || straight<8.0 || straight<(length as f64)*0.5 {continue;}
                path.clear();for mut p in [c,next] {while parent[p]!=usize::MAX {path.push(p);p=parent[p];}}
                if path.iter().map(|&p| depth[p]).max().unwrap_or(0)>=7
                    && path.iter().map(|&p| depth[p] as usize).sum::<usize>()>=path.len()*4 {
                    for &p in &path {bridged[p]=true;}
                }
            }
        }
    }
    for c in 0..n {if bridged[c] {nearest[c]=nearest[owner[c]];confident[c]=true;strength[c]=0.0;}}
}
