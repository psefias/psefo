import random,json,sys
random.seed(7); O=sys.argv[1]
with open(O+'/data/sales.jsonl','w') as f:
    for i in range(1_000_000):
        s=i%100
        f.write(json.dumps({"id":i,"store":f"Store {s:03}","year":2000+(i//100)%25,"product":f"P{random.randrange(5000):04}","units":random.randrange(1,50),"price":round(random.uniform(1,900),2),"note":None if i%3 else "ok"})+'\n')
