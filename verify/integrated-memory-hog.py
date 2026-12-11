import time
b = bytearray(1200 * 1024 * 1024)
for i in range(0, len(b), 4096):
    b[i] = 1
print("hog ready", flush=True)
time.sleep(2700)
