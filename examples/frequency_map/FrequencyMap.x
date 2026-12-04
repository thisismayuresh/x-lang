export Object function frequencyMap(Array array){
let Object arrayFrequencyHashMapObject = {}

print(array)

for (let i=0;i<=array.length-1;i++){
    if(arrayFrequencyHashMapObject[array[i]]){
        arrayFrequencyHashMapObject[array[i]]+=1
    }
    else{
        arrayFrequencyHashMapObject[array[i]]=1
    }
}
return arrayFrequencyHashMapObject;
}
