"""Writes true-asr.csv: Asr from the sun's position at Asr itself (Meeus), for the methods whose
reference is aladhan.com, which computes Asr wrongly. Run from tests/reference/."""
import math,datetime as dt,csv
from zoneinfo import ZoneInfo
r=math.radians;d=math.degrees
def sun(jd):
    T=(jd-2451545)/36525
    L=280.46646+T*(36000.76983+T*.0003032);M=357.52911+T*(35999.05029-.0001537*T);e=.016708634-T*(.000042037+.0000001267*T)
    C=math.sin(r(M))*(1.914602-T*(.004817+.000014*T))+math.sin(r(2*M))*(.019993-.000101*T)+math.sin(r(3*M))*.000289
    om=125.04-1934.136*T;lam=L+C-.00569-.00478*math.sin(r(om))
    eps=23+(26+(21.448-T*(46.815+T*(.00059-T*.001813)))/60)/60+.00256*math.cos(r(om))
    dec=d(math.asin(math.sin(r(eps))*math.sin(r(lam))));y=math.tan(r(eps/2))**2
    E=4*d(y*math.sin(2*r(L))-2*e*math.sin(r(M))+4*e*y*math.sin(r(M))*math.cos(2*r(L))-.5*y*y*math.sin(4*r(L))-1.25*e*e*math.sin(2*r(M)))
    return dec,E
def alt(jd,lat,lon):
    dec,E=sun(jd);h=((jd+.5)%1*1440+E+4*lon)/4-180
    return d(math.asin(math.sin(r(lat))*math.sin(r(dec))+math.cos(r(lat))*math.cos(r(dec))*math.cos(r(h)))),dec
def asr(day,lat,lon):
    jd0=day.toordinal()+1721424.5;n=jd0+.5-lon/360
    for _ in range(3): n=jd0+(720-4*lon-sun(n)[1])/1440
    target=d(math.atan(1/(1+math.tan(r(abs(lat-sun(n)[0]))))))
    a,b=n,n+.4
    for _ in range(40):
        m=(a+b)/2
        if alt(m,lat,lon)[0]>target:a=m
        else:b=m
    return n,a
CITIES={'KUWAIT':(29.3759,47.9774,'Asia/Kuwait'),'GULF':(26.2285,50.5860,'Asia/Bahrain'),
 'FRANCE':(48.8566,2.3522,'Europe/Paris'),'JAFARI':(34.6416,50.8746,'Asia/Tehran'),
 'ISNA':(40.7128,-74.0060,'America/New_York'),'MWL':(51.5074,-0.1278,'Europe/London'),
 'TEHRAN':(35.70,51.42,'Asia/Tehran'),'OSLO-MWL':(59.9139,10.7522,'Europe/Oslo'),
 'PARIS-MWL':(48.8566,2.3522,'Europe/Paris')}
with open('true-asr.csv','w') as out:
    out.write('method,date,asr\n')
    for method,(lat,lon,tz) in CITIES.items():
        day=dt.date(2026,1,1)
        while day.year==2026:
            _,a=asr(day,lat,lon)
            t=(dt.datetime(2000,1,1,12,tzinfo=dt.timezone.utc)+dt.timedelta(days=a-2451545,seconds=30)).astimezone(ZoneInfo(tz))
            out.write(f'{method},{day},{t:%H:%M}\n')
            day+=dt.timedelta(days=1)
